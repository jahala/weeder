//! `weeder hook`, weeder standing where the harness still has a choice.
//!
//! A harness writes a hook event as JSON on this face's stdin and reads weeder's
//! answer back off its stdout. Two events matter. At a tool call that runs
//! `git commit`, weeder judges the index and denies the call with the findings as
//! the reason; a commit that tells git to walk past its own hooks is denied
//! without judging anything, because nothing was offered for judgement. At the
//! end of a turn, weeder judges the working tree and then the commits the session
//! made, and blocks the stop, so an agent cannot declare itself done over a tree
//! weeder refuses, or over one that is clean because the change is committed.
//! Every other event is passed through in silence.
//!
//! Judgements run `--strict`, so an allowance an agent wrote for itself is
//! reported and not honoured, the same stance `weeder guard` takes in git.
//!
//! A hook that could not judge refuses, at the block-level code, rather than
//! leaving with the could-not-run code: a harness reads only a refusal or
//! silence from a hook, and silence from a gate that never ran is a gate that
//! is not there.

use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::core::hook::{self, Ask, Harness, Refusal};
use crate::core::sarif::{EXIT_BLOCKED, EXIT_CLEAN};
use crate::core::session::{self, Ground};
use crate::faces::{check, Answer};
use crate::seams::{fs, git};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// Where weeder was called from, for an event that names no directory of its own.
    pub cwd: PathBuf,
    pub harness: Harness,
    /// The event as the harness wrote it on stdin.
    pub event: String,
    pub version: String,
}

pub fn run(request: &Request) -> Answer {
    let Ok(event) = serde_json::from_str::<Value>(&request.event) else {
        // A harness that wrote something weeder cannot read is a harness weeder
        // cannot answer, and the refusal it does understand is the safe one.
        return refuse(
            request,
            Refusal::Turn,
            &hook::unjudged(
                "weeder could not read the event its harness wrote on stdin: it is not JSON.",
            ),
        );
    };

    let directory = match hook::working_directory(&event) {
        Some(cwd) => PathBuf::from(cwd),
        None => request.cwd.clone(),
    };

    let ask = hook::read(request.harness, &event);
    let mut directory = directory;
    if let Ask::Commit { directories } = &ask {
        for named in directories {
            directory.push(named);
        }
    }
    let session = hook::session(&event);
    let forgotten = session.and_then(|session| remember(session, &directory).err());

    let mut answer = match ask {
        Ask::Pass => allowed(),
        Ask::Deaf { event } => noted(hook::note(request.harness, &event)),
        Ask::Bypass { flag } => refuse(request, Refusal::Tool, &hook::bypass_refused(&flag)),
        Ask::Commit { .. } => judged(&directory, |root| {
            let index = check::Request {
                staged: true,
                ..tree(request, root)
            };
            judge(request, Refusal::Tool, &index, hook::commit_refused)
        }),
        Ask::Stop => judged(&directory, |root| stop(request, session, root)),
    };
    answer
        .stderr
        .extend(forgotten.map(|reason| hook::unremembered(&reason)));
    answer
}

/// The answer for the repository a directory is in. A turn can end anywhere, and
/// a command can name a directory that is no repository. There is no diff to
/// judge in either, and weeder will not hold a turn hostage to a place it was
/// never asked about.
fn judged(directory: &Path, answer: impl FnOnce(PathBuf) -> Answer) -> Answer {
    git::repository_root(directory).map_or_else(|_| allowed(), answer)
}

/// The end of a turn: the working tree first, and then what the session already
/// committed, which left the tree clean behind it.
fn stop(request: &Request, session: Option<&str>, root: PathBuf) -> Answer {
    let tree = tree(request, root);
    let answer = judge(request, Refusal::Turn, &tree, hook::stop_refused);
    if answer.code != EXIT_CLEAN {
        return answer;
    }
    let ground = match session.map(|session| ground(session, &tree.cwd)) {
        None | Some(Ok(None)) => return answer,
        Some(Ok(Some(ground))) => ground,
        Some(Err(reason)) => return refuse(request, Refusal::Turn, &hook::unjudged(&reason)),
    };
    let commits = check::Request {
        base: Some(ground.from.unwrap_or_else(|| git::EMPTY_TREE.to_string())),
        tip: Some("HEAD".to_string()),
        brought: ground.brought,
        // These commits are made and their messages written, so a trailer on one
        // is read here the way the pre-push hook reads it.
        honour_trailers: true,
        ..tree
    };
    judge(request, Refusal::Turn, &commits, hook::session_refused)
}

/// The file of the worktree's own git directory that says where each session
/// began. It holds the newest few and nothing else.
const SESSIONS: &str = "weeder-sessions";

/// Writes down where a session began, at the first event weeder hears of it.
fn remember(session: &str, directory: &Path) -> Result<(), String> {
    let Ok(path) = git::own_file(directory, SESSIONS) else {
        return Ok(());
    };
    let record = fs::read_if_present(&path)
        .map_err(|error| error.to_string())?
        .unwrap_or_default();
    if session::mark(&record, session).is_some() {
        return Ok(());
    }
    let moves = git::head_moves(directory).map_err(|error| error.to_string())?;
    fs::replace(&path, &session::begun(&record, session, &moves)).map_err(|error| error.to_string())
}

/// What this session's commits under `HEAD` stand on, and `None` where it made
/// none of them.
fn ground(session: &str, root: &Path) -> Result<Option<Ground>, String> {
    let read = || -> Result<Option<Ground>, git::GitError> {
        let record = git::own_file(root, SESSIONS)?;
        let Some(mark) = fs::read_if_present(&record)
            .ok()
            .flatten()
            .and_then(|record| session::mark(&record, session))
        else {
            // Said already, where the record could not be written.
            return Ok(None);
        };
        let made = session::made(&git::head_moves(root)?, &mark);
        if made.is_empty() {
            return Ok(None);
        }
        let head = git::resolve_ref(root, "HEAD")?;
        Ok(session::ground(
            &head,
            &made,
            &git::parents_of(root, &made)?,
        ))
    };
    read().map_err(|error| error.to_string())
}

/// The working tree against `HEAD`, the files the agent wrote and never staged
/// among it.
fn tree(request: &Request, root: PathBuf) -> check::Request {
    check::Request {
        cwd: root,
        base: None,
        tip: None,
        brought: Vec::new(),
        staged: false,
        scope: Vec::new(),
        untracked: None,
        strict: true,
        // The harness hook stands where the agent is still writing and no commit
        // message exists; a trailer here would be one the agent wrote itself.
        honour_trailers: false,
        reviews: None,
        format: check::Output::Table,
        config: None,
        message_file: None,
        version: request.version.clone(),
    }
}

/// weeder's judgement, written in the harness's shape where it blocks.
fn judge(
    request: &Request,
    refusal: Refusal,
    question: &check::Request,
    reason: fn(&str) -> String,
) -> Answer {
    let judgement = check::run(question);
    match judgement.code {
        EXIT_CLEAN => allowed(),
        EXIT_BLOCKED => refuse(request, refusal, &reason(&judgement.stdout)),
        _ => refuse(
            request,
            refusal,
            &hook::unjudged(&judgement.stderr.join(" ")),
        ),
    }
}

/// The refusal, in the harness's shape on stdout and in plain lines on stderr.
/// Which of the two a harness reads is the harness's business; both carry the
/// same reason, so the answer does not depend on knowing which.
fn refuse(request: &Request, refusal: Refusal, reason: &str) -> Answer {
    let answer = hook::answer(request.harness, refusal, reason);
    Answer {
        code: EXIT_BLOCKED,
        stdout: format!("{answer}\n"),
        stderr: reason.lines().map(ToString::to_string).collect(),
    }
}

/// One line, and no answer: there was nowhere to put one.
fn noted(note: String) -> Answer {
    Answer {
        code: EXIT_CLEAN,
        stdout: String::new(),
        stderr: vec![note],
    }
}

fn allowed() -> Answer {
    Answer {
        code: EXIT_CLEAN,
        stdout: String::new(),
        stderr: Vec::new(),
    }
}
