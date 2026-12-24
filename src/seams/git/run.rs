//! Starting git, and turning what it answered into a value or a refusal.

use std::ffi::OsStr;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitError {
    NotARepository { path: String },
    UnknownRef { reference: String },
    Refused { command: String, message: String },
    Unavailable { message: String },
}

impl std::fmt::Display for GitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GitError::NotARepository { path } => write!(
                f,
                "{path} is not inside a git repository, so there is no diff to judge. run weeder from a working tree."
            ),
            GitError::UnknownRef { reference } => write!(
                f,
                "this repository resolves no ref named {reference}. pass --base a ref it has, such as origin/main."
            ),
            GitError::Refused { command, message } => {
                write!(f, "git {command} failed: {message}.")
            }
            GitError::Unavailable { message } => {
                write!(f, "weeder could not run git: {message}. install git, or put it on PATH.")
            }
        }
    }
}

impl std::error::Error for GitError {}

/// One git invocation whose answer is read as text even where some of it is not
/// utf-8. A diff carries the bytes of the files it is about, and a repository
/// with one latin-1 source file in it would otherwise leave weeder unable to judge
/// anything else in the change. Nothing is lost that a rule reads: a rule
/// matches ascii shapes, and utf-8 never spells an ascii character with a byte
/// above 127, so a byte that gets replaced was never part of one. Every other
/// question weeder asks git has a sha, a ref or a setting for an answer, and those
/// are still read strictly, bytes weeder cannot read there are a refusal.
pub(super) fn run_lossy(directory: &Path, arguments: &[&str]) -> Result<String, GitError> {
    run_lossy_with(directory, &[], arguments)
}

/// The same, with settings of weeder's own in front of the command.
pub(super) fn run_lossy_with(
    directory: &Path,
    settings: &[&str],
    arguments: &[&str],
) -> Result<String, GitError> {
    let attempt = attempt_with(directory, settings, arguments)?;
    if attempt.code == 0 {
        Ok(String::from_utf8_lossy(&attempt.stdout).into_owned())
    } else {
        Err(attempt.refusal(arguments))
    }
}

/// One git invocation that must have worked. Anything but success is a refusal
/// carrying git's own first line.
pub(super) fn run(directory: &Path, arguments: &[&str]) -> Result<String, GitError> {
    let attempt = attempt(directory, arguments)?;
    if attempt.code == 0 {
        String::from_utf8(attempt.stdout).map_err(|error| GitError::Refused {
            command: arguments.join(" "),
            message: error.to_string(),
        })
    } else {
        Err(attempt.refusal(arguments))
    }
}

/// What one git invocation left behind, exit code and all. Some questions weeder
/// asks, is this an ancestor, is this setting there, git answers by leaving
/// with a code, and those are answers rather than failures.
pub(super) struct Attempt {
    pub(super) code: i32,
    pub(super) stdout: Vec<u8>,
    pub(super) stderr: String,
}

impl Attempt {
    /// git's answer as one line of text. Every question asked this way has a
    /// sha, a ref or a setting for an answer; bytes weeder cannot read as utf-8
    /// are a refusal rather than a guess.
    pub(super) fn text(&self, arguments: &[&str]) -> Result<String, GitError> {
        String::from_utf8(self.stdout.clone())
            .map(|text| text.trim_end().to_string())
            .map_err(|error| GitError::Refused {
                command: arguments.join(" "),
                message: error.to_string(),
            })
    }

    pub(super) fn refusal(&self, arguments: &[&str]) -> GitError {
        GitError::Refused {
            command: arguments.join(" "),
            message: first_line(&self.stderr),
        }
    }
}

/// One git invocation. git reads its settings from the person running it as
/// well as from the repository, global and system files both, so every setting
/// that would change what weeder reads is named on the command line instead:
/// `core.quotepath` for every call, and the shape of a diff in `diff`.
pub(super) fn attempt(directory: &Path, arguments: &[&str]) -> Result<Attempt, GitError> {
    attempt_with(directory, &[], arguments)
}

/// The same, with settings of weeder's own in front of the command.
pub(super) fn attempt_with(
    directory: &Path,
    settings: &[&str],
    arguments: &[&str],
) -> Result<Attempt, GitError> {
    let arguments: Vec<&OsStr> = arguments.iter().map(|word| OsStr::new(*word)).collect();
    attempt_os(directory, settings, &arguments)
}

/// One git invocation with a list written to it. A child that answers with more
/// than a pipe holds would fill it and stop while weeder was still writing, and
/// weeder would stop waiting for a reader that is itself waiting, so the writing
/// goes out on a thread of its own and the reading happens here. A caller with
/// an index of its own names it, and git leaves the repository's alone.
pub(super) fn attempt_writing(
    directory: &Path,
    arguments: &[&str],
    index: Option<&Path>,
    input: Vec<u8>,
) -> Result<Attempt, GitError> {
    let unavailable = |error: std::io::Error| GitError::Unavailable {
        message: error.to_string(),
    };
    let mut child = Command::new("git")
        .arg("-C")
        .arg(directory.as_os_str())
        .args(["-c", "core.quotepath=false"])
        .args(arguments)
        .envs(index.map(|index| ("GIT_INDEX_FILE", index)))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(unavailable)?;

    // A git that has answered everything it was asked leaves before the last of
    // the input reaches it, and the write fails with a closed pipe. That is an
    // answer arriving early rather than a failure, and what git wrote is read
    // below either way.
    let writing = child.stdin.take().map(|mut pipe| {
        std::thread::spawn(move || {
            let _ = pipe.write_all(&input);
        })
    });
    let output = child.wait_with_output().map_err(unavailable)?;
    if let Some(writing) = writing {
        let _ = writing.join();
    }

    Ok(Attempt {
        code: output.status.code().unwrap_or(-1),
        stdout: output.stdout,
        stderr: String::from_utf8_lossy(&output.stderr).to_string(),
    })
}

/// The same invocation, with settings of weeder's own in front of it and
/// arguments that are paths rather than words. A path this machine hands weeder
/// is not promised to be utf-8, and a worktree is named by one.
pub(super) fn attempt_os(
    directory: &Path,
    settings: &[&str],
    arguments: &[&OsStr],
) -> Result<Attempt, GitError> {
    let output = Command::new("git")
        .arg("-C")
        .arg(directory.as_os_str())
        .args(["-c", "core.quotepath=false"])
        .args(settings.iter().flat_map(|setting| ["-c", setting]))
        .args(arguments)
        .output()
        .map_err(|error| GitError::Unavailable {
            message: error.to_string(),
        })?;

    Ok(Attempt {
        // A git killed by a signal leaves with no code of its own, and weeder
        // must read that as a refusal rather than as any particular answer.
        code: output.status.code().unwrap_or(-1),
        stdout: output.stdout,
        stderr: String::from_utf8_lossy(&output.stderr).to_string(),
    })
}

pub(super) fn first_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("git said nothing")
        .to_string()
}
