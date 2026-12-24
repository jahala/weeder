//! Where a repository keeps itself, and the settings it keeps there.

use crate::seams::git::run::{attempt, run, GitError};
use std::path::{Path, PathBuf};

/// The working tree a path sits in. git refuses `rev-parse --show-toplevel`
/// when the path is outside every repository, and that is the only refusal this
/// question has.
pub fn repository_root(start: &Path) -> Result<PathBuf, GitError> {
    let output = run(start, &["rev-parse", "--show-toplevel"]).map_err(|error| match error {
        GitError::Refused { .. } => GitError::NotARepository {
            path: start.display().to_string(),
        },
        other => other,
    })?;
    Ok(PathBuf::from(output.trim_end()))
}

/// Where this repository looks for its hooks.
pub fn hooks_path(root: &Path) -> Result<PathBuf, GitError> {
    let path = run(root, &["rev-parse", "--git-path", "hooks"])?;
    Ok(root.join(path.trim_end()))
}

/// The git directory every worktree of this repository shares, as an absolute
/// path: where its configuration, its own hooks and weeder's record live, none
/// of which reaches a commit or travels with a clone. In the main worktree it is
/// the git directory itself; a linked worktree has a private one of its own
/// under it, which holds none of those.
pub fn common_dir(root: &Path) -> Result<PathBuf, GitError> {
    let path = run(
        root,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )?;
    Ok(PathBuf::from(path.trim_end()))
}

/// A file kept in the git directory for this worktree alone, by git or by
/// weeder: it is in no tree and no commit, and goes when the worktree does.
pub fn own_file(directory: &Path, name: &str) -> Result<PathBuf, GitError> {
    let path = run(
        directory,
        &["rev-parse", "--path-format=absolute", "--git-path", name],
    )?;
    Ok(PathBuf::from(path.trim_end()))
}

/// A setting in this repository's own configuration, or `None` where it carries
/// none. The repository's file alone is read: a setting a person keeps in their
/// global configuration is theirs, and weeder must not put it back as if it were
/// this repository's.
pub fn config_get(root: &Path, key: &str) -> Result<Option<String>, GitError> {
    let arguments = ["config", "--local", "--get", key];
    let attempt = attempt(root, &arguments)?;
    match attempt.code {
        0 => Ok(Some(attempt.text(&arguments)?)),
        1 => Ok(None),
        _ => Err(attempt.refusal(&arguments)),
    }
}

/// A setting written into this repository's own configuration.
pub fn config_set(root: &Path, key: &str, value: &str) -> Result<(), GitError> {
    run(root, &["config", "--local", key, value]).map(|_| ())
}

/// A setting taken out of this repository's own configuration. A setting that
/// was not there is already gone; git spells that refusal 5.
pub fn config_unset(root: &Path, key: &str) -> Result<(), GitError> {
    let arguments = ["config", "--local", "--unset", key];
    let attempt = attempt(root, &arguments)?;
    match attempt.code {
        0 | 5 => Ok(()),
        _ => Err(attempt.refusal(&arguments)),
    }
}
