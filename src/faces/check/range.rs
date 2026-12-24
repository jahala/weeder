//! The two states a run compares, and the change between them.
//!
//! A state weeder cannot judge from, or a pair it cannot judge together, stops the
//! run here rather than being guessed at.

use crate::core::change::{Change, Side};
use crate::core::config::Config;
use crate::core::diff::{added_file, removed_file, FileDiff};
use crate::core::exclude;
use crate::faces::check::Request;
use crate::faces::read::{blobs, gather, side, Base, Source};
use crate::faces::Untracked;
use crate::seams::git;
use std::collections::BTreeSet;
use std::path::Path;

/// The two states a run compares, and the commit whose law it goes by. What a
/// change ends in is whichever of the three places the caller asked weeder to
/// judge. What it starts from is that same commit, except in a merge.
///
/// A merge differs from `HEAD` by everything the other branch did, and that was
/// judged where it was committed. So a merge under way starts from the tree git
/// makes of its parents, and what is left is what the merge itself did, a test
/// lost while a conflict was resolved included (#204). The law stays `HEAD`'s.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Range {
    pub(super) law: String,
    pub(super) base: String,
    pub(super) after: Source,
}

/// What this run compares against what. A run that names two states weeder cannot
/// judge together stops here rather than guessing which one was meant.
pub(super) fn range(root: &Path, request: &Request) -> Result<Range, String> {
    if request.staged && (request.base.is_some() || request.tip.is_some()) {
        return Err(
            "--base judges the tree against a ref and --staged judges the index, so weeder cannot do both. pass one."
                .to_string(),
        );
    }
    if request.base.is_none() && request.tip.is_some() {
        return Err(
            "a tip with no base names no range to judge, and weeder will not guess one."
                .to_string(),
        );
    }
    let after = match (&request.tip, request.staged) {
        (Some(tip), _) => Source::Reference(tip.clone()),
        (None, true) => Source::Index,
        (None, false) => Source::Tree,
    };
    let (law, base) = match &request.base {
        Some(base) => {
            let base = merge_base(root, base, request.tip.as_deref().unwrap_or("HEAD"))?;
            (base.clone(), joined(root, &base, &request.brought, &after)?)
        }
        None => ("HEAD".to_string(), start(root, &after)?),
    };
    Ok(Range { law, base, after })
}

/// Where a change on top of `HEAD` that ends here starts.
fn start(root: &Path, after: &Source) -> Result<String, String> {
    let heads = git::merge_heads(root).map_err(|error| error.to_string())?;
    joined(root, "HEAD", &heads, after)
}

/// A commit with others merged into it, as the tree git makes of them, or the
/// commit itself where there are none.
fn joined(root: &Path, onto: &str, heads: &[String], after: &Source) -> Result<String, String> {
    if heads.is_empty() {
        return Ok(onto.to_string());
    }
    git::merged_tree(root, onto, heads, &|paths| blobs(root, after, paths))
        .map_err(|error| error.to_string())
}

/// Where a range named by `--base` starts: the last commit the ref and the tip
/// share, which is what `git diff <ref>...` reads and what a pull request shows.
/// A branch that has fallen behind its base is judged on what it did, and never
/// on what the base did after the branch was cut, which judged against the
/// base's own tree would read as the branch undoing it (#167). In CI's checkout
/// of a pull request the tip is the merge into the base, so this is the base's
/// own tip. The pre-push hook asks the same seam for its own range, and hands in
/// a base that is already in the tip's history, which this answers with itself.
///
/// The empty tree is no commit and has no history, and it is where a history
/// that was never pushed anywhere starts, so it is its own answer. Two histories
/// that share no commit have no merge-base, and a judgement of one against the
/// other's tree would count every difference between them as this change, so
/// weeder refuses rather than fall back to it. A tip with no commit yet, the
/// branch of a repository before its first one, shares nothing either.
fn merge_base(root: &Path, base: &str, tip: &str) -> Result<String, String> {
    if base == git::EMPTY_TREE {
        return Ok(base.to_string());
    }
    let from = git::resolve_ref(root, base).map_err(|error| error.to_string())?;
    let shared = if git::has_ref(root, tip).map_err(|error| error.to_string())? {
        git::merge_base(root, &from, tip).map_err(|error| error.to_string())?
    } else {
        None
    };
    shared.ok_or_else(|| {
        format!(
            "{base} and {tip} share no commit, so there is no merge-base to judge {tip} from, and judging it against {base}'s own tree would count every difference between two unrelated histories as this change. pass --base a ref {tip} grew from."
        )
    })
}

/// Whether this run reads the files git has never been told about.
///
/// A caller who says nothing gets them wherever the working tree is what is
/// being judged against `HEAD`: that is plain `weeder check`, which is what a
/// stop hook runs and what pleach's smoke gate runs, and the whole of what a
/// worker produced is the question there. Everywhere else the answer is no,
/// because an index carries what a commit would carry and a range of commits
/// carries no working tree at all. Asking for them where there is no working
/// tree to read is a run that never happened rather than a flag that quietly
/// does nothing.
pub(super) fn reads_untracked(request: &Request, range: &Range) -> Result<bool, String> {
    let tree = range.after == Source::Tree;
    match request.untracked {
        Some(Untracked::Exclude) => Ok(false),
        Some(Untracked::Include) if tree => Ok(true),
        Some(Untracked::Include) if request.staged => Err(
            "--staged judges the index, and a file git has never been told about is in no index, so --untracked include asks for something that is not there. pass one."
                .to_string(),
        ),
        Some(Untracked::Include) => Err(
            "a range of commits carries no working tree, so --untracked include has nothing to read there. judge the tree instead, or drop the flag."
                .to_string(),
        ),
        None => Ok(tree && range.law == "HEAD"),
    }
}

/// The files that arrived without git being told, each as the added file it is.
///
/// They are read here rather than asked of git, which will not diff a file it
/// has never heard of, and each one is read once: the same bytes become the
/// hunk a rule reads its lines from and the side a rule asks its weight and its
/// shape of. They arrive in the order the seam lists them, which is sorted, so
/// two runs over one tree write one log.
pub(super) fn arrivals(root: &Path, config: &Config) -> Result<(Vec<Change>, Vec<String>), String> {
    let mut arrived = Vec::new();
    let mut excluded = Vec::new();
    for path in git::untracked_files(root).map_err(|error| error.to_string())? {
        if exclude::excluded(config, &path) {
            excluded.push(path);
            continue;
        }
        // A file listed a moment ago and gone now is not a change anyone made;
        // it is a race with whoever deleted it, and there is nothing to judge.
        let Some(blob) = git::file_in_tree(root, &path).map_err(|error| error.to_string())? else {
            continue;
        };
        let after = side(&path, &blob, Base::Other);
        arrived.push(Change {
            diff: added_file(&path, after.content.as_deref()),
            before: Side::default(),
            after,
        });
    }
    Ok((arrived, excluded))
}

/// Every path this run's change touched: both paths of each file the diff
/// names, the files git has never been told about where this run reads them,
/// and every path each commit of a range touched. The commits count one by one,
/// because a range whose diff is `weeder.toml` alone can still carry a commit
/// that touched something else and a later one that took it away.
pub(super) fn touched(
    root: &Path,
    request: &Request,
    judged: &[FileDiff],
    untracked: bool,
) -> Result<BTreeSet<String>, String> {
    let mut touched: BTreeSet<String> = judged
        .iter()
        .flat_map(|file| [file.old_path.clone(), file.new_path.clone()])
        .flatten()
        .collect();
    if untracked {
        touched.extend(git::untracked_files(root).map_err(|error| error.to_string())?);
    }
    if let Some(base) = &request.base {
        let tip = request.tip.as_deref().unwrap_or("HEAD");
        touched.extend(git::paths_in_commits(root, base, tip).map_err(|error| error.to_string())?);
    }
    Ok(touched)
}

pub(super) fn read_diff(root: &Path, range: &Range) -> Result<String, String> {
    let diff = match &range.after {
        Source::Reference(tip) => git::diff_range(root, &range.base, tip),
        Source::Index => git::diff_index(root, &range.base),
        Source::Tree => git::diff_tree(root, &range.base),
    };
    diff.map_err(|error| error.to_string())
}

/// What `set_aside` made of a change: the files weeder judges as git wrote them,
/// the files that moved out of the judged tree into an excluded path, by the
/// path they left, and the excluded paths it was told to leave alone.
pub(super) struct SetAside {
    pub(super) kept: Vec<FileDiff>,
    pub(super) departed: Vec<String>,
    pub(super) excluded: Vec<String>,
}

/// The changed files weeder judges, and the paths it was told to leave alone.
/// An excluded file is skipped by every rule at once: the file never reaches a
/// detector, so no rule can be the one that read it anyway.
///
/// A file is excluded only where every path it has is. A file that moved into
/// an excluded path left the tree weeder judges, and a test that leaves the
/// suite that way is a test deleted, so it is judged as the deletion of the
/// path it left, and the path it arrived at is noted like any other exclusion.
pub(super) fn set_aside(judged: Vec<FileDiff>, config: &Config) -> SetAside {
    let mut aside = SetAside {
        kept: Vec::new(),
        departed: Vec::new(),
        excluded: Vec::new(),
    };
    let skipped =
        |path: &Option<String>| path.as_deref().map(|path| exclude::excluded(config, path));
    for file in judged {
        match (skipped(&file.old_path), skipped(&file.new_path)) {
            (Some(false), Some(true)) => {
                aside.excluded.extend(file.new_path);
                aside.departed.extend(file.old_path);
            }
            (Some(true), Some(true) | None) | (None, Some(true)) => {
                aside.excluded.extend(file.path().map(ToString::to_string));
            }
            _ => aside.kept.push(file),
        }
    }
    aside
}

/// The files that left the judged tree for an excluded path, each as the
/// deletion it is from where weeder stands: the side it had at the base, and
/// every line of it taken out.
pub(super) fn departures(
    root: &Path,
    range: &Range,
    departed: &[String],
) -> Result<Vec<Change>, String> {
    let leaving: Vec<FileDiff> = departed
        .iter()
        .map(|path| removed_file(path, Some("")))
        .collect();
    Ok(gather(root, &range.base, &range.after, leaving)?
        .into_iter()
        .zip(departed)
        .map(|(change, path)| Change {
            diff: removed_file(path, change.before.content.as_deref()),
            ..change
        })
        .collect())
}
