//! Commits, and what one says about another.

use crate::core::session::Move;
use crate::seams::git::diff::resolve_base;
use crate::seams::git::run::{attempt, run, run_lossy, GitError};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The tree object every git repository shares for "nothing at all". A
/// repository before its first commit has no `HEAD`, and this is how git itself
/// spells the state such a repository is diffed against.
pub const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

/// The commit a ref names, or `UnknownRef` when the repository has no such ref.
pub fn resolve_ref(root: &Path, reference: &str) -> Result<String, GitError> {
    let revision = format!("{reference}^{{commit}}");
    match run(root, &["rev-parse", "--verify", "--quiet", &revision]) {
        Ok(output) => Ok(output.trim_end().to_string()),
        Err(GitError::Refused { .. }) => Err(GitError::UnknownRef {
            reference: reference.to_string(),
        }),
        Err(other) => Err(other),
    }
}

/// The commit a ref names, then its parents in order: one for an ordinary
/// commit, two for a merge, none for a root.
pub fn commit_and_parents(root: &Path, reference: &str) -> Result<Vec<String>, GitError> {
    let commit = resolve_ref(root, reference)?;
    let output = run(root, &["rev-list", "--parents", "--max-count=1", &commit])?;
    Ok(output.split_whitespace().map(ToString::to_string).collect())
}

/// The parents of each of these commits, in order, asked of git at once.
pub fn parents_of(
    root: &Path,
    commits: &BTreeSet<String>,
) -> Result<BTreeMap<String, Vec<String>>, GitError> {
    if commits.is_empty() {
        return Ok(BTreeMap::new());
    }
    let mut arguments = vec!["rev-list", "--no-walk=unsorted", "--parents"];
    arguments.extend(commits.iter().map(String::as_str));
    let listed = run(root, &arguments)?;
    Ok(listed
        .lines()
        .filter_map(|line| {
            let mut commits = line.split_whitespace().map(ToString::to_string);
            Some((commits.next()?, commits.collect()))
        })
        .collect())
}

/// Where `HEAD` has been in this worktree, newest first, as git's own log of it
/// says. A `HEAD` with no commit yet has been nowhere, and a repository told to
/// keep no log remembers nothing.
pub fn head_moves(root: &Path) -> Result<Vec<Move>, GitError> {
    if !has_ref(root, "HEAD")? {
        return Ok(Vec::new());
    }
    let logged = run_lossy(
        root,
        &[
            "log",
            "--walk-reflogs",
            "--date=raw",
            "--format=%H%x00%gd%x00%gs",
            "HEAD",
        ],
    )?;
    Ok(logged
        .lines()
        .filter_map(|line| {
            let mut fields = line.split('\u{0}');
            let commit = fields.next()?.to_string();
            // `HEAD@{1766600000 +0100}`: the seconds are when.
            let at = fields.next()?.split_once('{')?.1;
            let at = at.split([' ', '}']).next()?.to_string();
            let how = fields.next()?.to_string();
            Some(Move { commit, at, how })
        })
        .collect())
}

/// Whether a ref resolves at all.
pub fn has_ref(root: &Path, reference: &str) -> Result<bool, GitError> {
    match resolve_ref(root, reference) {
        Ok(_) => Ok(true),
        Err(GitError::UnknownRef { .. }) => Ok(false),
        Err(other) => Err(other),
    }
}

/// The messages of the commits a range carries, newest first, for the trailers
/// an author wrote there. A base of the empty tree names no commit to start
/// after, so the range is the tip's whole history. What the range brought in from
/// elsewhere speaks for itself and not for the range, so its messages stay out.
pub fn commit_messages(
    root: &Path,
    base: &str,
    tip: &str,
    brought: &[String],
) -> Result<Vec<String>, GitError> {
    let commit = resolve_base(root, base)?;
    if !has_ref(root, tip)? {
        return Ok(Vec::new());
    }
    let tip = resolve_ref(root, tip)?;
    let range = if commit == EMPTY_TREE {
        tip
    } else {
        format!("{commit}..{tip}")
    };
    // A commit message is whatever its author typed, and a trailer written in a
    // message with a byte weeder cannot read still has to be honoured.
    let mut arguments = vec!["log", "--format=%B%x00", &range];
    if !brought.is_empty() {
        arguments.push("--not");
        arguments.extend(brought.iter().map(String::as_str));
    }
    let output = run_lossy(root, &arguments)?;
    Ok(output
        .split('\u{0}')
        .map(str::trim)
        .filter(|message| !message.is_empty())
        .map(ToString::to_string)
        .collect())
}

/// Every path any commit of a range touched, each named once. A rename is the
/// two paths it is, the one left and the one arrived at. A merge names what it
/// wrote itself, the paths where it differs from every parent, and never what it
/// brought in from a side whose commits are already judged or already the base.
pub fn paths_in_commits(root: &Path, base: &str, tip: &str) -> Result<Vec<String>, GitError> {
    let commit = resolve_base(root, base)?;
    if !has_ref(root, tip)? {
        return Ok(Vec::new());
    }
    let tip = resolve_ref(root, tip)?;
    let range = if commit == EMPTY_TREE {
        tip
    } else {
        format!("{commit}..{tip}")
    };
    let listed = run_lossy(
        root,
        &[
            "log",
            "--format=",
            "--name-only",
            "-z",
            "--no-renames",
            "--diff-merges=dense-combined",
            &range,
        ],
    )?;
    let mut paths: Vec<String> = listed
        .split('\u{0}')
        .filter(|path| !path.is_empty())
        .map(ToString::to_string)
        .collect();
    paths.sort();
    paths.dedup();
    Ok(paths)
}

/// When each line of a file was last touched, as seconds since the epoch, in
/// line order. A path git will not blame, untracked, or gone, has no ages,
/// and a rule that needs one reports nothing rather than guessing.
pub fn blame_line_times(root: &Path, path: &str) -> Result<Vec<i64>, GitError> {
    let arguments = ["blame", "--line-porcelain", "--", path];
    let attempt = attempt(root, &arguments)?;
    if attempt.code != 0 {
        return Ok(Vec::new());
    }
    // The porcelain form writes one header block per line of the file, and
    // `author-time` inside it. The file's own text arrives on lines opening
    // with a tab, so a source line that itself starts with `author-time` can
    // never be read as a header.
    Ok(String::from_utf8_lossy(&attempt.stdout)
        .lines()
        .filter_map(|line| line.strip_prefix("author-time "))
        .filter_map(|seconds| seconds.trim().parse::<i64>().ok())
        .collect())
}

/// Whether one commit is already in another's history. git answers this with an
/// exit code rather than a refusal, so a "no" is an answer and not a failure.
pub fn is_ancestor(root: &Path, ancestor: &str, descendant: &str) -> Result<bool, GitError> {
    let arguments = ["merge-base", "--is-ancestor", ancestor, descendant];
    let attempt = attempt(root, &arguments)?;
    match attempt.code {
        0 => Ok(true),
        1 => Ok(false),
        _ => Err(attempt.refusal(&arguments)),
    }
}

/// The last commit two refs share, or `None` where they share none at all.
pub fn merge_base(root: &Path, left: &str, right: &str) -> Result<Option<String>, GitError> {
    let arguments = ["merge-base", left, right];
    let attempt = attempt(root, &arguments)?;
    match attempt.code {
        0 => Ok(Some(attempt.text(&arguments)?)),
        1 => Ok(None),
        _ => Err(attempt.refusal(&arguments)),
    }
}

/// Whether every commit `tip` reaches is already on some remote, so a push of it
/// carries no commit the remote lacks. A tag on a released commit is the usual
/// case. `rev-list` prints nothing both for that and for a history the remotes
/// never saw, through `unpublished_boundary`, so this is asked first.
pub fn is_published(root: &Path, tip: &str) -> Result<bool, GitError> {
    let output = run(
        root,
        &["rev-list", "--max-count=1", tip, "--not", "--remotes"],
    )?;
    Ok(output.trim().is_empty())
}

/// The commit just outside what `tip` adds to everything the remotes already
/// carry, where a branch no remote has seen begins. `None` when there is no
/// such commit: either the whole history is unpublished, or none of it is,
/// which `is_published` tells apart.
pub fn unpublished_boundary(root: &Path, tip: &str) -> Result<Option<String>, GitError> {
    let output = run(root, &["rev-list", "--boundary", tip, "--not", "--remotes"])?;
    Ok(output
        .lines()
        .find_map(|line| line.strip_prefix('-'))
        .map(|commit| commit.trim().to_string()))
}

/// The branch that is checked out, or `None` on a detached HEAD, which is no
/// branch at all.
pub fn current_branch(root: &Path) -> Result<Option<String>, GitError> {
    let arguments = ["symbolic-ref", "--quiet", "--short", "HEAD"];
    let attempt = attempt(root, &arguments)?;
    match attempt.code {
        0 => Ok(Some(attempt.text(&arguments)?)),
        1 => Ok(None),
        _ => Err(attempt.refusal(&arguments)),
    }
}
