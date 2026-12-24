//! The paths a repository holds, tracked and untracked.

use crate::seams::git::run::{run_lossy, GitError};
use std::path::Path;

/// Every path the repository holds, as the index carries them: what a commit
/// built from this change would have in it. A rule that asks what a pattern
/// covers, or what an import points at, is asking about these.
pub fn tracked_paths(root: &Path) -> Result<Vec<String>, GitError> {
    let output = run_lossy(root, &["ls-files", "-z"])?;
    let mut paths: Vec<String> = output
        .split('\u{0}')
        .filter(|path| !path.is_empty())
        .map(ToString::to_string)
        .collect();
    paths.sort();
    paths.dedup();
    Ok(paths)
}

/// Every file the tree holds, as git sees it: what is tracked, and what is
/// untracked and not ignored. A scan judges the repository as it is, so a file
/// a worker wrote and never staged counts, and a file the ignore rules hide is
/// not part of the tree at all.
pub fn tree_files(root: &Path) -> Result<Vec<String>, GitError> {
    listing(
        root,
        &[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ],
    )
}

/// The half of that the repository has never been told about: what a worker
/// wrote and never staged, with the ignore rules still keeping out what they
/// keep out. It is listed the way `tree_files` lists the whole tree, so a run
/// that judges these files judges them in the same order every time.
pub fn untracked_files(root: &Path) -> Result<Vec<String>, GitError> {
    listing(root, &["ls-files", "-z", "--others", "--exclude-standard"])
}

/// One `ls-files` listing, read as the paths it names. `-z` so a path with a
/// newline or a quote in it arrives whole. git lists a path once per index
/// entry, and a file staged in more than one is still one file.
pub(super) fn listing(root: &Path, arguments: &[&str]) -> Result<Vec<String>, GitError> {
    let listed = run_lossy(root, arguments)?;
    let mut paths: Vec<String> = listed
        .split('\u{0}')
        .filter(|path| !path.is_empty())
        .map(ToString::to_string)
        .collect();
    paths.sort();
    paths.dedup();
    Ok(paths)
}
