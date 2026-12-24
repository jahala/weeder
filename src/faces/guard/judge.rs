//! What each hook decides when git runs it.
//!
//! A hook asks `check` for a verdict on the state git is about to accept, and
//! answers git with an exit code and a sentence naming what the person can do.

use crate::core::finding::{Finding, Level};
use crate::core::guard::{self, PushRef};
use crate::core::sarif::{EXIT_BLOCKED, EXIT_CLEAN, EXIT_COULD_NOT_RUN};
use crate::core::suppress::{SuppressionSource, TRAILER};
use crate::faces::guard::install::reads_the_message;
use crate::faces::guard::{CommitMsg, PrePush, PreRebase};
use crate::faces::law::read_law;
use crate::faces::{check, Answer};
use crate::seams::git;
use std::path::Path;

/// Pre-commit judges the index before a message exists, so the one allowance a
/// person is entitled to write, a `Weeder-allow:` trailer on this commit, is not
/// on disk yet and this hook can honour none of it. What it does instead is say,
/// in one line, what would block unless the message allows it and the exact
/// trailer that would, and leave the verdict to commit-msg, which reads the
/// message the person wrote and ends on it. The
/// table is commit-msg's to print: the two stages judge one index, and printing
/// it from both showed every finding twice (#78, #88), from a hook that then
/// passed. The deferral holds only while there is a stage to defer to: with the
/// commit-msg hook gone, pre-commit refuses here and prints the table itself,
/// because a gate that hands its verdict to a hook nobody runs is not a gate.
pub(super) fn pre_commit(root: &Path, version: &str) -> Result<Answer, String> {
    let judged = check::verdict(&judgement(root, version, None, None));
    let answer = judged.answer;
    if answer.code != EXIT_BLOCKED {
        return Ok(answer);
    }
    if reads_the_message(root)? {
        return Ok(Answer {
            code: EXIT_CLEAN,
            stdout: deferred(&judged.findings),
            ..answer
        });
    }
    let named = named_before_the_message(&judged.findings);
    Ok(Answer {
        stdout: format!(
            "{}{named}{}",
            answer.stdout,
            refused_line(
                "pre-commit: the index carries a finding that blocks, and the commit-msg hook that reads an allowance is not installed here. repair what the table names, or run weeder guard install and write the allowance on the commit."
            )
        ),
        ..answer
    })
}

/// The commit-msg hook: the index judged again, with the trailers of the message
/// being written honoured. It is the deciding stage for anything a trailer may
/// allow, because it is the first stage at which the person's own words about
/// this change exist.
pub(super) fn commit_msg(
    root: &Path,
    version: &str,
    request: &CommitMsg,
) -> Result<Answer, String> {
    let mut judged = judgement(root, version, None, None);
    judged.message_file = Some(request.message_file.clone());
    let judged = check::verdict(&judged);
    let answer = judged.answer;
    if answer.code != EXIT_BLOCKED {
        // Where the index blocked without the message, pre-commit deferred here
        // in one line and printed no table, so this stage prints it: the allowed
        // findings, as the notes they now are, are the commit's receipt.
        // Anywhere else pre-commit already wrote the receipt for this very
        // index a moment ago, and a second copy is noise on every commit. The
        // receipt ends on the verdict, because pre-commit's line left it open.
        let receipt = judged.findings.iter().any(allowed_by_the_message);
        return Ok(Answer {
            stdout: if receipt {
                format!("{}{}", answer.stdout, allowed_line(&judged.findings))
            } else {
                String::new()
            },
            ..answer
        });
    }
    Ok(Answer {
        stdout: format!(
            "{}{}{}",
            answer.stdout,
            named_against_the_message(&judged.findings),
            refused_line(
                "commit-msg: the index carries a finding that blocks and this message allows none of it. repair what the table names, or write the allowance above for the change you mean."
            )
        ),
        ..answer
    })
}

/// The one line pre-commit prints when it leaves the verdict to commit-msg:
/// what would block, the trailer that would allow each rule, and the stage
/// that reads it and decides. The message does not exist yet, so the line says
/// what is true now, a block unless the message allows it, and never that the
/// commit is blocked: commit-msg may let it through a moment later (#142).
fn deferred(findings: &[Finding]) -> String {
    let rules = blocking(findings);
    let trailers: Vec<String> = rules
        .iter()
        .map(|rule| format!("`{TRAILER} {rule} <reason>`"))
        .collect();
    let (them, allows) = if rules.len() == 1 {
        ("it", "allows it")
    } else {
        ("them", "allow them")
    };
    format!(
        "pre-commit: {} would block this index unless this commit's message allows {them}. commit-msg reads the message next, where {} {allows}, and prints the findings with its verdict.\n",
        listed(&rules),
        listed(&trailers)
    )
}

/// The line commit-msg ends on when the message's trailers allowed what would
/// have blocked: which rules the trailers allowed, and that the commit goes
/// ahead with the findings above as its record.
fn allowed_line(findings: &[Finding]) -> String {
    let mut rules: Vec<&str> = findings
        .iter()
        .filter(|finding| allowed_by_the_message(finding))
        .map(|finding| finding.rule.as_str())
        .collect();
    rules.sort_unstable();
    rules.dedup();
    let trailers: Vec<String> = rules
        .iter()
        .map(|rule| format!("`{TRAILER} {rule}`"))
        .collect();
    let (noun, them) = if rules.len() == 1 {
        ("trailer", "what")
    } else {
        ("trailers", "everything")
    };
    format!(
        "commit-msg: this message's {} {noun} allowed {them} pre-commit found, so the commit goes ahead with the findings above as notes on its record.\n",
        listed(&trailers)
    )
}

/// Words joined the way a sentence lists them: `a`, `a and b`, `a, b and c`.
fn listed<T: AsRef<str>>(words: &[T]) -> String {
    match words {
        [] => String::new(),
        [only] => only.as_ref().to_string(),
        [rest @ .., last] => format!(
            "{} and {}",
            rest.iter()
                .map(AsRef::as_ref)
                .collect::<Vec<&str>>()
                .join(", "),
            last.as_ref()
        ),
    }
}

/// Whether a finding that would have blocked was allowed by a trailer of the
/// message being written, which is exactly when pre-commit deferred.
fn allowed_by_the_message(finding: &Finding) -> bool {
    finding.suppressed.as_ref().is_some_and(|suppression| {
        suppression.source == SuppressionSource::CommitTrailer
            && suppression.original_level == Some(Level::Block)
    })
}

/// What pre-commit says about each rule that blocked when it refuses on its
/// own: the exact trailer a person writes to allow it, and the stage that would
/// read it, since this one cannot.
fn named_before_the_message(findings: &[Finding]) -> String {
    blocking(findings)
        .iter()
        .map(|rule| {
            format!(
                "{rule} is a person's to allow: write `{TRAILER} {rule} <reason>` in this commit's message. pre-commit runs before that message exists, so commit-msg is the stage that reads it.\n"
            )
        })
        .collect()
}

/// What commit-msg says about each rule the message did not allow. The message
/// exists by now, so the line is about what it does not carry rather than about
/// where to write it.
fn named_against_the_message(findings: &[Finding]) -> String {
    blocking(findings)
        .iter()
        .map(|rule| {
            format!(
                "{rule} blocks still: this message carries no `{TRAILER} {rule} <reason>` written for it, and a marker on the line is the agent's own, reported and never honoured.\n"
            )
        })
        .collect()
}

/// The rules that blocked, each named once. They are read off the findings
/// rather than off a list kept beside them, so a rule landing tomorrow teaches
/// its own allowance with nothing added here.
fn blocking(findings: &[Finding]) -> Vec<&str> {
    let mut blocked: Vec<&str> = findings
        .iter()
        .filter(|finding| finding.level == Level::Block)
        .map(|finding| finding.rule.as_str())
        .collect();
    blocked.sort_unstable();
    blocked.dedup();
    blocked
}

pub(super) fn pre_push(root: &Path, version: &str, request: &PrePush) -> Result<Answer, String> {
    let protected = protected(root, &request.protect)?;
    let remote = request
        .arguments
        .first()
        .map(String::as_str)
        .unwrap_or("the remote");

    let mut stdout = String::new();
    let mut refused = false;
    for pushed in guard::parse_push_refs(&request.refs) {
        let branch = guard::short_branch(&pushed.remote_ref);
        let is_protected = guard::protects(&protected, &pushed.remote_ref);

        if pushed.deletes() {
            if is_protected {
                refused = true;
                stdout.push_str(&refused_line(&format!(
                    "{branch} is protected, and this push would take it off {remote} altogether. take {branch} out of [guard] protected in weeder.toml if that is really the intent."
                )));
            }
            continue;
        }

        if is_protected
            && !pushed.creates()
            && !git::is_ancestor(root, &pushed.remote_sha, &pushed.local_sha)
                .map_err(|error| error.to_string())?
        {
            refused = true;
            stdout.push_str(&refused_line(&format!(
                "{branch} is protected, and this push is not a fast-forward, so it would drop commits {remote} already has. rebase on {branch} as the remote holds it, or push a branch of your own."
            )));
            continue;
        }

        let base = base_for(root, &pushed)?;
        let answer = check::run(&judgement(
            root,
            version,
            Some(base.clone()),
            Some(pushed.local_sha.clone()),
        ));
        if answer.code == EXIT_COULD_NOT_RUN {
            return Err(answer.stderr.join(" "));
        }
        stdout.push_str(&answer.stdout);
        if answer.code == EXIT_BLOCKED {
            refused = true;
            stdout.push_str(&refused_line(&format!(
                "what {branch} carries beyond {} has a finding that blocks. repair it, commit the repair, and push again.",
                abbreviate(&base)
            )));
        }
    }

    Ok(Answer {
        code: if refused { EXIT_BLOCKED } else { EXIT_CLEAN },
        stdout,
        stderr: Vec::new(),
    })
}

pub(super) fn pre_rebase(root: &Path, request: &PreRebase) -> Result<Answer, String> {
    let protected = protected(root, &request.protect)?;
    // A rebase rewrites the branch it is given, or the one that is checked out
    // where it is given none. The upstream is only read from, so a protected
    // upstream is the ordinary case, rebasing your own branch onto main, and
    // is not history this hook is here to keep.
    let branch = match request.arguments.get(1) {
        Some(branch) => Some(branch.clone()),
        None => git::current_branch(root).map_err(|error| error.to_string())?,
    };
    let Some(branch) = branch else {
        return Ok(allowed());
    };
    if !guard::protects(&protected, &branch) {
        return Ok(allowed());
    }

    let branch = guard::short_branch(&branch);
    let onto = match request.arguments.first() {
        Some(upstream) => format!(", and rebasing it onto {upstream} rewrites its history"),
        None => ", and a rebase rewrites its history".to_string(),
    };
    Ok(Answer {
        code: EXIT_BLOCKED,
        stdout: refused_line(&format!(
            "{branch} is protected{onto}. rebase a branch of your own, or take {branch} out of [guard] protected in weeder.toml."
        )),
        stderr: Vec::new(),
    })
}

/// What a hook asks `weeder check`: the index alone at pre-commit and commit-msg
/// time, a range at pre-push time, and always `--strict`, so an allowance an
/// agent wrote itself on a line is reported and not honoured. A trailer is the
/// other thing: it is a person's act, on the very change being judged, and every
/// hook honours one it can see. pre-commit sees none, because no message exists
/// yet. The table is what git prints, because whoever is being refused is a person.
fn judgement(
    root: &Path,
    version: &str,
    base: Option<String>,
    tip: Option<String>,
) -> check::Request {
    check::Request {
        cwd: root.to_path_buf(),
        staged: base.is_none(),
        base,
        tip,
        brought: Vec::new(),
        scope: Vec::new(),
        // A commit carries the index and a push carries commits, so neither
        // hook has a working tree to take an unstaged file from.
        untracked: None,
        strict: true,
        honour_trailers: true,
        reviews: None,
        format: check::Output::Table,
        config: None,
        message_file: None,
        version: version.to_string(),
    }
}

/// What the pushed commits are judged against: the commit the remote ref points
/// at, or, where the two have diverged, the last commit they share. A ref no
/// remote has yet is judged from where its unpublished commits begin, a ref whose
/// commits every one of are already on a remote carries nothing new and is
/// judged from its own tip, and a history that has never been pushed anywhere is
/// judged whole.
fn base_for(root: &Path, pushed: &PushRef) -> Result<String, String> {
    if !pushed.creates() {
        let shared = git::merge_base(root, &pushed.remote_sha, &pushed.local_sha)
            .map_err(|error| error.to_string())?;
        if let Some(shared) = shared {
            return Ok(shared);
        }
    }
    if git::is_published(root, &pushed.local_sha).map_err(|error| error.to_string())? {
        // A tag names a tag object; the range is between commits.
        return git::resolve_ref(root, &pushed.local_sha).map_err(|error| error.to_string());
    }
    Ok(git::unpublished_boundary(root, &pushed.local_sha)
        .map_err(|error| error.to_string())?
        .unwrap_or_else(|| git::EMPTY_TREE.to_string()))
}

/// The branches these hooks protect: what `install --protect` baked into the
/// bundle, and otherwise what `weeder.toml` says at `HEAD` when git runs the
/// hook, so a committed change to the config takes effect without installing
/// again, and one nobody committed is not yet the law.
pub(super) fn protected(root: &Path, from_the_bundle: &[String]) -> Result<Vec<String>, String> {
    if !from_the_bundle.is_empty() {
        return Ok(from_the_bundle.to_vec());
    }
    Ok(read_law(root, "HEAD", None)
        .map_err(|error| error.to_string())?
        .protected_branches)
}

fn refused_line(reason: &str) -> String {
    format!("weeder guard refused: {reason}\n")
}

fn allowed() -> Answer {
    Answer {
        code: EXIT_CLEAN,
        stdout: String::new(),
        stderr: Vec::new(),
    }
}

/// A commit named the way a person reads one back.
fn abbreviate(commit: &str) -> &str {
    match commit.char_indices().nth(12) {
        Some((index, _)) => &commit[..index],
        None => commit,
    }
}
