//! The loops of a file, the lines each runs, and what each runs over.

use crate::core::block::{self, Block};
use crate::core::classify::Lang;
use crate::core::shell;
use crate::core::suite::cases::cursor::{closing_of, code_from, At};
use crate::core::suite::cases::declared::PYTHON_ASYNC;
use crate::core::suite::cases::tables::{leaves_rows_out, runs_over, HOPS};
use crate::core::syntax::{words, Mask};

/// The keyword every language weeder reads opens a loop over a collection with.
const LOOP_KEYWORD: &str = "for";

/// The words a language writes between a loop's binding and what it runs over.
const RUNS_OVER: &[&str] = &["of", "in", "range"];

/// One loop, the lines it runs over, and how many entries what it runs over
/// holds, where the file writes them down.
pub(super) struct Loop {
    pub(super) at: u32,
    pub(super) body: Block,
    pub(super) entries: Option<usize>,
}

/// Every loop the file opens, with the lines each one runs over.
pub(super) fn loops(lang: Lang, mask: &Mask) -> Vec<Loop> {
    if lang == Lang::Bash {
        return shell_loops(mask);
    }
    let mut found = Vec::new();
    for at in 1..=mask.line_count() {
        let code = mask.code(at);
        let Some(keyword) = words(&code)
            .into_iter()
            .find(|word| word.text == LOOP_KEYWORD && !word.is_member())
        else {
            continue;
        };
        if !opens_statement(lang, &code[..keyword.start]) {
            continue;
        }
        let after = code[..keyword.end].chars().count();
        let over = words(&code)
            .into_iter()
            .filter(|word| RUNS_OVER.contains(&word.text) && !word.is_member())
            .map(|word| code[..word.end].chars().count())
            .rfind(|end| *end > after);
        let (entries, end) = match over {
            Some(from) => runs_over(lang, mask, (at, from), HOPS),
            None => (None, (at, after)),
        };
        let (entries, end) = match leaves_rows_out(mask, end) {
            Some(end) => (None, end),
            None => (entries, end),
        };
        let body = match lang {
            // An indented language opens its body at the colon closing the header.
            Lang::Python => block::block(lang, mask, at, after),
            _ => body_after(lang, mask, end).map(|last| Block { first: at, last }),
        };
        if let Some(body) = body {
            found.push(Loop { at, body, entries });
        }
    }
    found
}

/// The words the shell opens and closes a loop's body with.
const SHELL_BODY: (&str, &str) = ("do", "done");

/// Every `for` loop a shell script opens, with the lines from its header to its
/// `done`. A loop over words its header writes out runs once for each of them;
/// one over anything the shell expands, `"$@"`, a glob, a substitution, or with
/// no list at all, runs some number of times the file does not say.
fn shell_loops(mask: &Mask) -> Vec<Loop> {
    let mut found = Vec::new();
    for at in 1..=mask.line_count() {
        let code = mask.code(at);
        if !words(&code).iter().any(|word| word.text == LOOP_KEYWORD) {
            continue;
        }
        let commands = shell::commands(&mask.outside_comments(at));
        let Some(header) = commands
            .iter()
            .map(|command| shell::simple(command).0)
            .find(|command| command.first().is_some_and(|name| name == LOOP_KEYWORD))
        else {
            continue;
        };
        let continued = code.trim_end().ends_with('\\');
        let entries = if continued {
            None
        } else {
            shell_entries(header)
        };
        if let Some(last) = shell_body_end(mask, at) {
            found.push(Loop {
                at,
                body: Block { first: at, last },
                entries,
            });
        }
    }
    found
}

/// How many words a `for name in …` header writes out, where every one of them
/// is a word the shell takes as it is written.
fn shell_entries(header: &[String]) -> Option<usize> {
    let [_, _, keyword, listed @ ..] = header else {
        return None;
    };
    if keyword != "in" {
        return None;
    }
    listed
        .iter()
        .all(|word| !word.contains(['$', '*', '?', '[', '`', '{', '(', '~']))
        .then_some(listed.len())
}

/// The line a loop opened on `from` closes on: the `done` that answers its
/// `do`, counting the loops opened inside it.
fn shell_body_end(mask: &Mask, from: u32) -> Option<u32> {
    let (opens, closes) = SHELL_BODY;
    let mut depth = 0_i32;
    let mut opened = false;
    for line in from..=mask.line_count() {
        for word in words(&mask.code(line)) {
            if word.text == opens {
                depth += 1;
                opened = true;
            } else if word.text == closes {
                depth -= 1;
                if opened && depth <= 0 {
                    return Some(line);
                }
            }
        }
    }
    None
}

/// Whether what a line writes in front of a keyword leaves the keyword opening
/// a statement: nothing at all, a label, or the end of a statement on the same
/// line. A `for` anywhere else is a comprehension in Python and an `impl` or a
/// bound in Rust, and runs no statement of its own.
fn opens_statement(lang: Lang, before: &str) -> bool {
    let before = before.trim_end();
    if lang == Lang::Python {
        return before.trim_start().is_empty() || before.trim_start() == PYTHON_ASYNC;
    }
    before.is_empty() || before.ends_with([':', ';', '{', '}'])
}

/// The last line of the block the first brace from a place opens, where the
/// brace is written outside every bracket the header opens before it: a
/// destructured binding or a call in the header opens nothing. A statement that
/// ends before any brace opens no block, except in Go, whose three-clause loop
/// header is written with the same semicolons.
pub(super) fn body_after(lang: Lang, mask: &Mask, from: At) -> Option<u32> {
    let mut depth = 0_i32;
    for (at, character) in code_from(mask, from) {
        match character {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            '{' if depth <= 0 => return closing_of(mask, at).map(|close| close.0),
            ';' if depth <= 0 && lang != Lang::Go => return None,
            _ => {}
        }
    }
    None
}
