//! `weeder check`, the diff judged.
//!
//! With no flags weeder judges the index plus the working tree against `HEAD`:
//! everything a worker changed, staged or not, which is what pleach's smoke gate
//! sees after it stages a node's files. `--staged` judges the index alone, the
//! view a pre-commit hook has. `--base <ref>` judges the tree against the
//! merge-base of that ref and `HEAD`, what `git diff <ref>...` reads and what a
//! pull request shows: the view CI has of a branch, and the one a branch that
//! has fallen behind its base needs before it is pushed. While a merge is under
//! way the first two start from the merge git makes of its parents instead, so
//! weeder judges what the merge did and never what it brought in.
//!
//! A file git has never been told about is in none of those diffs, and most of
//! what an agent writes is one. So the default mode reads them too, as what they
//! are: added files, with nothing before them. `--untracked` says otherwise
//! either way, and the index and a range keep their own meanings, because an
//! index holds what it holds and a history has no working tree in it.
//!
//! Every mode is judged under `weeder.toml` as the base of its range carries it,
//! `HEAD` or that merge-base, and never under the copy the change holds: a law the
//! judged change could write would let it switch the judge off. A base law this
//! weeder cannot read judges only the change that rewrites `weeder.toml` and
//! nothing else, at the catalogue's levels, so a renamed key can be migrated.
//!
//! A run that cannot reach a judgement, no repository, an unreadable ref, a
//! config weeder cannot parse, leaves with exit 3 and says why on stderr. A gate
//! that could not run must never look like a gate that passed.

mod allowance;
mod evidence;
mod range;
mod report;

use crate::core::collection;
use crate::core::config::Config;
use crate::core::diff::{parse_diff, FileDiff};
use crate::core::exclude;
use crate::core::finding::{Finding, Level};
use crate::core::law;
use crate::core::rules;
use crate::core::sarif::{EXIT_BLOCKED, EXIT_CLEAN};
use crate::core::suppress::{apply_suppressions, parse_inline_suppressions};
use crate::core::unread;
use crate::faces::check::allowance::{approval, complaint, refusal, restored, trailers};
use crate::faces::check::evidence::{
    callers, collection, elsewhere, hierarchy, programs, unread_paths, workflows,
};
use crate::faces::check::range::{
    arrivals, departures, range, read_diff, reads_untracked, set_aside, touched, SetAside,
};
use crate::faces::check::report::{could_not_run, write};
use crate::faces::law::{read_law, written_law, LawError};
use crate::faces::read::gather;
use crate::faces::{Answer, Format, Untracked};
use crate::seams::git;
use std::collections::BTreeSet;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// Where weeder was called from; the repository is found from here.
    pub cwd: PathBuf,
    /// Judge the tree against the merge-base of this ref and the tip, `HEAD`
    /// unless `tip` names another, instead of against `HEAD`.
    pub base: Option<String>,
    /// Judge this ref against `base` rather than the working tree. It is the
    /// view a pre-push hook needs, which must judge the commits being pushed
    /// and not whatever the checkout happens to be holding.
    pub tip: Option<String>,
    /// The commits the range from `base` took in from elsewhere, which were
    /// somebody else's to answer for. The range starts from `base` with them
    /// merged in, so what is left is what the range did itself.
    pub brought: Vec<String>,
    /// Judge the index alone.
    pub staged: bool,
    /// The paths a change may touch. Every file is judged whatever the scope;
    /// X2 (rules-prod) reports a file outside it. Empty leaves `weeder.toml` in charge.
    pub scope: Vec<String>,
    /// Whether the files git has never been told about are part of the change.
    /// `None` leaves it to the mode: they are, wherever the working tree is
    /// being judged against `HEAD`, and are not anywhere else.
    pub untracked: Option<Untracked>,
    /// Report suppressed findings at their own level, and refuse to guess.
    pub strict: bool,
    /// Whether `--strict` still honours an allowance a person wrote in a commit
    /// message. It is for the caller that judges a change the message travels
    /// with: the commit-msg hook reads the message being written, the pre-push
    /// hook reads the messages of the commits being pushed, and in both the
    /// trailer is a person's act on this very change. An inline marker is the
    /// agent's own line and is never honoured here, whatever this says.
    pub honour_trailers: bool,
    /// What the forge said about the pull request's reviews: its head, every
    /// review, and each reviewer's permission, as a file of the forge's own
    /// answers. Under `--strict` a trailer is honoured where a person with
    /// write access approved the judged commit; see `core::review`.
    pub reviews: Option<PathBuf>,
    pub format: Output,
    /// Read `weeder.toml` from here instead of from the base of the range.
    pub config: Option<PathBuf>,
    /// The message of the commit being prepared, for its `Weeder-allow:` trailers.
    /// A pre-commit gate has no commit to read, so a hook hands the message in.
    pub message_file: Option<PathBuf>,
    pub version: String,
}

/// How `check` writes what it found. The two reports every face writes, and the
/// one only a pull request reads: the comment, whose links need to know where
/// the judged commit's files are, so the caller hands that in rather than core
/// reading it from wherever it runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Output {
    Sarif,
    Table,
    Markdown {
        /// The address a finding's path is appended to, such as
        /// `https://github.com/owner/repo/blob/<sha>`. Without one a place is
        /// written as code and links nowhere.
        links: Option<String>,
    },
}

impl From<Format> for Output {
    fn from(format: Format) -> Output {
        match format {
            Format::Sarif => Output::Sarif,
            Format::Table => Output::Table,
        }
    }
}

/// What a run judged: the bytes a caller writes and the code it leaves with,
/// and the findings behind them. A face that only reports takes the answer; the
/// pre-commit hook takes the findings too, because it names the trailer that
/// would allow each rule that blocked, and a rule id read back out of a rendered
/// table would be weeder parsing its own prose.
pub struct Verdict {
    pub answer: Answer,
    pub findings: Vec<Finding>,
}

pub fn run(request: &Request) -> Answer {
    verdict(request).answer
}

pub fn verdict(request: &Request) -> Verdict {
    match judge(request) {
        Ok(verdict) => verdict,
        // A run that never judged anything has no findings to hand over, and
        // saying so with an empty list is what keeps a caller from reading a
        // failure as a clean tree.
        Err(reason) => Verdict {
            answer: could_not_run(request, &reason),
            findings: Vec::new(),
        },
    }
}

fn judge(request: &Request) -> Result<Verdict, String> {
    let root = git::repository_root(&request.cwd).map_err(|error| error.to_string())?;
    let range = range(&root, request)?;
    let approval = approval(&root, request)?;
    // The law comes from where the range starts, never from what it judges.
    let stated = match read_law(&root, &range.law, request.config.as_deref()) {
        Err(LawError::Unreached(reason)) => return Err(reason),
        stated => stated,
    };
    // Asked before anything is judged: a run that cannot do what it was asked
    // never happened, and refusing after the work is a refusal that cost time.
    let untracked = reads_untracked(request, &range)?;
    let diff = read_diff(&root, &range)?;
    let judged: Vec<FileDiff> = parse_diff(&diff).map_err(|error| {
        format!("weeder could not read the diff git produced: {error}. report it with the change that caused it.")
    })?;
    let (config, law_notice) = in_force(stated, || touched(&root, request, &judged, untracked))?;
    // The excluded paths leave here, before anything reads them: a file no
    // rule judges has no suppression to honour and no malformed one to
    // complain about either. What it has is a note, so the exclusion is in the log.
    let SetAside {
        kept,
        departed,
        mut excluded,
    } = set_aside(judged, &config);

    let mut changes = gather(&root, &range.base, &range.after, kept)?;
    changes.extend(departures(&root, &range, &departed)?);
    if untracked {
        let (arrived, set_aside) = arrivals(&root, &config)?;
        changes.extend(arrived);
        excluded.extend(set_aside);
    }
    written_law(&changes)?;
    // Read after the change is whole, so an allowance written beside a line of
    // a file nobody staged counts the way one in a staged file does.
    let (inline, malformed) = parse_inline_suppressions(changes.iter().map(|change| &change.diff));
    let scope = scope(request, &config);
    // The excluded paths leave the repository's paths too: a rule that reads
    // what the tree holds, to resolve an import or to work out what a pattern
    // hides, reads the same repository every other rule was handed.
    let paths: Vec<String> = git::tracked_paths(&root)
        .map_err(|error| error.to_string())?
        .into_iter()
        .filter(|path| !exclude::excluded(&config, path))
        .collect();
    let callers = callers(&root, &changes, &scope)?;
    let hierarchy = hierarchy(&root, &range.after, &changes, &paths)?;
    // The settings are read once, here: the rule that judges what a line hides
    // and the refusal below both need the same reading, and reading them twice
    // would be two answers to one question.
    let collection = collection(&changes, &paths);
    let workflows = workflows(&root, &range.after, &changes, &paths)?;
    let programs = programs(&root, &range.after, &changes, &paths)?;
    let helpers = &config.test_assertions;
    let elsewhere = elsewhere(&root, &range.after, &changes, &paths, helpers)?;
    let mut findings = rules::check::evaluate(&rules::check::Judgement {
        changes: &changes,
        config: &config,
        scope: &scope,
        paths: &paths,
        callers: &callers,
        hierarchy: &hierarchy,
        collection: &collection,
        workflows: &workflows,
        programs: &programs,
        elsewhere: &elsewhere,
    });
    findings.extend(exclude::notices(&config, &excluded));
    findings.extend(unread::notice(&unread_paths(&changes)));
    findings.extend(law_notice);
    if request.strict {
        if let Some(unreadable) = malformed.first() {
            return Err(refusal(unreadable));
        }
        if let Some(unreadable) = collection.unreadable.first() {
            return Err(format!(
                "{} under --strict weeder will not judge a change whose collection it cannot read.",
                unreadable.complaint()
            ));
        }
    }

    // The person's allowance is read first, so where a trailer and an inline
    // marker name the same rule the finding carries the trailer: the two differ
    // in what a strict run does with them, and the one a strict run may honour
    // is the one the finding has to be holding.
    let mut suppressions = trailers(request, &root)?;
    suppressions.extend(inline);
    let findings = apply_suppressions(findings, &suppressions);
    let findings = if request.strict {
        restored(findings, request, approval.as_ref())
    } else {
        findings
    };

    let code = if findings.iter().any(|finding| finding.level == Level::Block) {
        EXIT_BLOCKED
    } else {
        EXIT_CLEAN
    };

    Ok(Verdict {
        answer: Answer {
            code,
            stdout: write(&findings, request, &root, approval.as_ref(), &config.shapes),
            stderr: malformed
                .iter()
                .map(complaint)
                .chain(
                    collection
                        .unreadable
                        .iter()
                        .map(collection::Unreadable::complaint),
                )
                .collect(),
        },
        findings,
    })
}

/// The law this run judges by, and the notice it owes where the base's own
/// cannot be read. A base law this weeder cannot read still judges the one
/// change that repairs it, at the catalogue's levels and saying so, and nothing
/// else (#100). The change supplies no law of its own either way.
fn in_force(
    stated: Result<Config, LawError>,
    touched: impl FnOnce() -> Result<BTreeSet<String>, String>,
) -> Result<(Config, Option<Finding>), String> {
    match stated {
        Ok(config) => Ok((config, None)),
        Err(LawError::Unreadable { base, error }) => {
            if !law::migrates_the_law_alone(touched()?.iter().map(String::as_str)) {
                return Err(LawError::Unreadable { base, error }.to_string());
            }
            Ok((Config::default(), Some(law::notice(&base, &error))))
        }
        Err(unreached) => Err(unreached.to_string()),
    }
}

/// The paths this run allows the change to touch. `--scope` is what the caller
/// asked for on this run; with no flag, whatever `weeder.toml` states, which is
/// everything until a repository says otherwise.
pub(super) fn scope(request: &Request, config: &Config) -> Vec<String> {
    if request.scope.is_empty() {
        config.scope_globs.clone()
    } else {
        request.scope.clone()
    }
}
