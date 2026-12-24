//! Which commands are checks, and which commands cannot fail.
//!
//! A check is known by the command it runs, read the way a shell reads it, and
//! named by the words a check is called by.

use crate::core::settings::Entry;
use crate::core::shell::{self, Joint, Linked};

/// The words a check is called by. A command is a check where its program, or
/// the word it is told to run, is spelled with one of them: `pytest`, `cargo
/// test`, `npm run lint`, `golangci-lint`, `go vet`, `ruff check`.
const CHECKS: &[&str] = &["test", "lint", "check", "vet", "spec"];

/// The words a runner is told to run something else with, so the word after
/// them is what it runs: `npm run lint`, `poetry run pytest`.
const RUNS: &[&str] = &["run", "exec", "x"];

/// The shell's own words whose arguments are data rather than a check: the
/// conditional `test` and `[`, a word printed, a directory changed into.
const DATA: &[&str] = &[
    "test", "[", "[[", "echo", "printf", "cd", "true", ":", "exit", "export", "set",
];

/// The commands that cannot fail: what a check is answered with to stop it
/// failing, and what a script is left holding once it no longer runs one.
const SUCCEEDING: &[&str] = &["true", ":"];

/// The commands that only print.
const PRINTING: &[&str] = &["echo", "printf"];

/// The flag that tells a runner to pass when it finds nothing to run.
pub(super) const PASS_WITH_NOTHING: &str = "--passWithNoTests";

/// One check a script runs: the name it is run under, the line it is written
/// on, and what the script wrote to let it fail, where it wrote anything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Check {
    pub(super) name: String,
    pub(super) line: u32,
    pub(super) excused: Option<String>,
}

/// The lines of a script read as the command lines a shell runs: a line that
/// ends with a backslash or an operator carries on onto the next.
pub(super) fn command_lines(script: &[Entry]) -> Vec<(String, u32)> {
    let mut lines: Vec<(String, u32)> = Vec::new();
    let mut carried = false;
    for entry in script {
        let text = entry.text.trim();
        match lines.last_mut() {
            Some((held, _)) if carried => {
                held.push(' ');
                held.push_str(text.trim_end_matches('\\'));
            }
            _ => lines.push((text.trim_end_matches('\\').to_string(), entry.line)),
        }
        carried = text.ends_with('\\')
            || text.ends_with("||")
            || text.ends_with("&&")
            || text.ends_with('|');
    }
    lines
}

pub(super) fn checks(script: &[Entry]) -> Vec<Check> {
    let mut found = Vec::new();
    for (line, number) in command_lines(script) {
        let chain = shell::chain(&line);
        for (at, link) in chain.iter().enumerate() {
            let Some(name) = check_name(&link.words) else {
                continue;
            };
            found.push(Check {
                name,
                line: number,
                excused: excused_after(&chain, at),
            });
        }
    }
    found
}

/// What a command line writes after the command at `at` that makes it unable
/// to fail: a command that always succeeds after `||`, which answers a failure
/// anywhere in the list it closes, or `; exit 0` after it on the same line.
pub(super) fn excused_after(chain: &[Linked], at: usize) -> Option<String> {
    let mut joined = true;
    for link in &chain[at + 1..] {
        let (words, _) = shell::simple(&link.words);
        match link.joint {
            Joint::Or if joined && succeeds(words) => {
                return Some(format!("`|| {}`", words.join(" ")));
            }
            Joint::Then if is_exit_zero(words) => return Some("`; exit 0`".to_string()),
            Joint::Then | Joint::Start | Joint::Apart => joined = false,
            Joint::And | Joint::Or | Joint::Pipe => {}
        }
    }
    None
}

/// Whether a command cannot fail.
fn succeeds(words: &[String]) -> bool {
    let program = shell::program(words);
    SUCCEEDING.contains(&program) || is_exit_zero(words)
}

pub(super) fn is_exit_zero(words: &[String]) -> bool {
    shell::program(words) == "exit" && words.get(1).is_none_or(|code| code == "0")
}

/// The name a command is a check under, or nothing where it checks nothing:
/// its program, and the word it is told to run where it is told one, `npm
/// test`, `cargo test`, `go vet`, `pytest`, `python -m pytest`, `npm run
/// lint`. A path, an option or a value is not a name.
fn check_name(words: &[String]) -> Option<String> {
    let (words, _) = shell::simple(words);
    let program = shell::program(words);
    if program.is_empty() || DATA.contains(&program) {
        return None;
    }
    let mut named = vec![program.to_string()];
    let mut at = 1;
    while let Some(word) = words.get(at) {
        at += 1;
        // A module handed to an interpreter is the program it runs.
        if word == "-m" {
            continue;
        }
        if word.starts_with('-') || word.contains(['/', '.', '=', '@', '$']) {
            break;
        }
        named.push(word.clone());
        if !RUNS.contains(&word.as_str()) {
            break;
        }
    }
    let is_check =
        named.iter().any(|name| is_check_word(name)) || words.iter().any(|word| word == "--check");
    is_check.then(|| named.join(" "))
}

/// Whether a name is spelled with a word a check is called by: one of its
/// parts, split at a dash, an underscore or a colon, ends with one.
fn is_check_word(name: &str) -> bool {
    name.to_ascii_lowercase()
        .split(['-', '_', ':'])
        .any(|part| CHECKS.iter().any(|check| part.ends_with(check)))
}

/// What a command is, for telling the same command apart on two sides of a
/// change: the name it is a check under, or the program it runs.
pub(super) fn identity(words: &[String]) -> String {
    check_name(words).unwrap_or_else(|| shell::program(shell::simple(words).0).to_string())
}

/// Whether a command does something a script can fail at: anything but a word
/// printed, a command that always succeeds, and an exit.
pub(super) fn does_something(words: &[String]) -> bool {
    let (words, _) = shell::simple(words);
    let program = shell::program(words);
    !program.is_empty()
        && !SUCCEEDING.contains(&program)
        && !PRINTING.contains(&program)
        && program != "exit"
}
