//! `weeder guard`, weeder's judgement put where a harness cannot route around it.
//!
//! `install` writes four POSIX shell hooks that call this binary and points
//! `core.hooksPath` at the directory holding them, keeping whatever that setting
//! was so `uninstall` can put it back. `status` says whether each hook is still
//! live. The four hook subcommands are what those scripts run: git calls them,
//! and the code they leave with is git's answer, so a hook that could not judge
//! stops the operation rather than waving it through.
//!
//! The stages are not interchangeable. pre-commit sees the index and no message,
//! so it names the allowance a person could write and leaves the verdict to
//! commit-msg, which sees the message and is the deciding stage for anything a
//! trailer may allow. pre-push sees the commits themselves, messages and all.

mod install;
mod judge;

use crate::core::sarif::EXIT_COULD_NOT_RUN;
use crate::faces::guard::install::{install, status, uninstall};
use crate::faces::guard::judge::{commit_msg, pre_commit, pre_push, pre_rebase};
use crate::faces::Answer;
use crate::seams::git;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// Where weeder was called from; the repository is found from here.
    pub cwd: PathBuf,
    pub version: String,
    pub command: Command,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Install(Install),
    Status,
    Uninstall,
    PreCommit,
    CommitMsg(CommitMsg),
    PrePush(PrePush),
    PreRebase(PreRebase),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitMsg {
    /// The file git is having the message written in, which git hands the hook
    /// as its one argument.
    pub message_file: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Install {
    /// Where the hooks are written, relative to the repository root unless it is
    /// an absolute path. `None` keeps the directory an earlier install chose, or
    /// writes beside the shared git directory where there was none.
    pub hooks_dir: Option<PathBuf>,
    /// The branches the installed hooks protect. Empty leaves them reading
    /// `weeder.toml` at the moment git runs them.
    pub protect: Vec<String>,
    /// The binary the hooks will name, resolved by the caller: weeder's own path.
    pub binary: PathBuf,
    /// Whether to point git at weeder's hooks where it runs another
    /// directory's hooks today, rather than refuse.
    pub replace: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrePush {
    pub protect: Vec<String>,
    /// What git puts after the hook's name: the remote, then its URL.
    pub arguments: Vec<String>,
    /// What git writes on the hook's stdin, one line per ref being pushed.
    pub refs: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreRebase {
    pub protect: Vec<String>,
    /// What git puts after the hook's name: the upstream, and the branch being
    /// rebased where the caller named one.
    pub arguments: Vec<String>,
}

pub fn run(request: &Request) -> Answer {
    match judge(request) {
        Ok(answer) => answer,
        // A guard that could not do its work must never read as a guard that
        // allowed the change, so every failure leaves with exit 3 and says why.
        Err(reason) => Answer {
            code: EXIT_COULD_NOT_RUN,
            stdout: String::new(),
            stderr: vec![reason],
        },
    }
}

fn judge(request: &Request) -> Result<Answer, String> {
    let root = git::repository_root(&request.cwd).map_err(|error| error.to_string())?;
    match &request.command {
        Command::Install(install) => self::install(&root, install),
        Command::Status => status(&root),
        Command::Uninstall => uninstall(&root),
        Command::PreCommit => pre_commit(&root, &request.version),
        Command::CommitMsg(message) => commit_msg(&root, &request.version, message),
        Command::PrePush(push) => pre_push(&root, &request.version, push),
        Command::PreRebase(rebase) => pre_rebase(&root, rebase),
    }
}
