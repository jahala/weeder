//! The diffs weeder judges, asked for so that no setting and no attribute can
//! change what they show.

use crate::seams::git::history::{resolve_ref, EMPTY_TREE};
use crate::seams::git::run::{run, run_lossy_with, GitError};
use std::path::Path;

/// The number of context lines weeder asks for. Three is git's own default, and
/// rules that read the lines around a change get the same view a reviewer does.
const CONTEXT_LINES: &str = "--unified=3";

/// The working tree, staged or not, against the state a change starts from:
/// `HEAD` for everything a worker changed, which is what pleach's smoke gate
/// sees, and a branch's own start for what the branch did.
pub fn diff_tree(root: &Path, base: &str) -> Result<String, GitError> {
    diff(root, &[&resolve_tree(root, base)?])
}

/// The index alone, what a commit would carry.
pub fn diff_index(root: &Path, base: &str) -> Result<String, GitError> {
    diff(root, &["--cached", &resolve_tree(root, base)?])
}

/// One ref against another, the commits a range carries, with the working tree
/// having nothing to say about it. This is the view a pre-push hook needs: it
/// judges what is being pushed, not whatever the checkout happens to hold.
pub fn diff_range(root: &Path, base: &str, tip: &str) -> Result<String, GitError> {
    let tip = resolve_ref(root, tip)?;
    diff(root, &[&resolve_tree(root, base)?, &tip])
}

/// The commit a range starts from: a ref, the empty tree, or `HEAD`, which
/// before the first commit is the empty tree too. The empty tree is not a
/// commit, so `rev-parse --verify <it>^{commit}` refuses it, and it is still the
/// state a repository before its first commit is diffed against.
pub(super) fn resolve_base(root: &Path, base: &str) -> Result<String, GitError> {
    if base == EMPTY_TREE {
        return Ok(EMPTY_TREE.to_string());
    }
    match resolve_ref(root, base) {
        Err(GitError::UnknownRef { .. }) if base == "HEAD" => Ok(EMPTY_TREE.to_string()),
        resolved => resolved,
    }
}

/// The tree a diff starts from: what a commit holds, or a tree no commit
/// carries, the one git makes of a merge.
fn resolve_tree(root: &Path, base: &str) -> Result<String, GitError> {
    match run(
        root,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{base}^{{tree}}"),
        ],
    ) {
        Ok(tree) => Ok(tree.trim_end().to_string()),
        Err(GitError::Refused { .. }) => resolve_base(root, base),
        Err(other) => Err(other),
    }
}

/// Every diff weeder reads. `--text` because git otherwise takes an attribute
/// or one NUL byte as a reason to show no lines at all, and whoever writes the
/// change can write either; the face decides which files are blobs, by what
/// their paths and bytes are.
///
/// Everything else that shapes the text is named here too, because git reads a
/// person's global configuration as readily as the repository's: the `a/` and
/// `b/` a header names its paths with, which `diff.noprefix`,
/// `diff.mnemonicPrefix` and `diff.srcPrefix` would change, and the single
/// space a blank context line carries, which `diff.suppressBlankEmpty` drops.
fn diff(root: &Path, revisions: &[&str]) -> Result<String, GitError> {
    let mut arguments = vec![
        "diff",
        "--text",
        "--no-color",
        "--no-ext-diff",
        "--no-textconv",
        "--find-renames",
        "--src-prefix=a/",
        "--dst-prefix=b/",
        CONTEXT_LINES,
    ];
    arguments.extend_from_slice(revisions);
    run_lossy_with(root, &["diff.suppressBlankEmpty=false"], &arguments)
}
