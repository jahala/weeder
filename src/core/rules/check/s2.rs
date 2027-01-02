//! S2, an error was swallowed.
//!
//! Four shapes, all of them the moment a program learns something went wrong
//! and forgets it again.
//!
//! A handler whose body does nothing: the block a failure lands in, `catch` or
//! `except`, holding no statements or only the language's word for none. A
//! comment inside the block is an answer, so a block that says why it is empty
//! is left alone.
//!
//! A failure tested against the language's word for nothing, and a block that
//! answers by returning nothing. Go writes this one, and it is read narrowly on
//! purpose: the nil check is Go's ordinary punctuation, and only a block with
//! nothing in it is a failure going nowhere.
//!
//! A failure assigned to the name that means "throw this away". Every language
//! weeder reads spells that `_`.
//!
//! A fallible call turned into a value that cannot fail, with nothing asked
//! about what went wrong. The shell writes this one as `|| true` or `|| :`
//! after a command that threw its own error output away: whatever the command
//! did, the line succeeds and nothing of the failure is left. A `|| true` whose
//! error still prints is a script choosing to go on, and is left alone. So is
//! Rust's default for a lookup that found nothing: an `Option` holds no failure
//! to swallow, and weeder, which reads no types, knows one by the lookup the
//! chain starts from (#186).
//!
//! The last two are a choice a program may make on purpose, and the next
//! action asks for a comment saying why: one on the line, or alone on the line
//! above it, is that answer, and the line is left alone.

use crate::core::block;
use crate::core::classify::{FileKind, Lang};
use crate::core::finding::{Detection, Message, Region, Stamp};
use crate::core::rules::check::Judgement;
use crate::core::suite::vocab::mentions_failure;
use crate::core::syntax::{words, Mask, Word};

/// The name every language weeder reads gives a binding nobody will look at.
const DISCARD: &str = "_";

/// The member that turns either a failure or a missing value into a default.
const DEFAULTING: &str = "unwrap_or_default";

/// Members that look something up and answer with nothing where it is not
/// there. None of them can fail.
const LOOKUPS: &[&str] = &[
    "extension",
    "file_name",
    "file_stem",
    "find",
    "find_map",
    "first",
    "get",
    "last",
    "max",
    "max_by_key",
    "min",
    "min_by_key",
    "next",
    "next_back",
    "nth",
    "peek",
    "pop",
    "pop_back",
    "pop_front",
    "position",
    "rsplit_once",
    "split_first",
    "split_last",
    "split_once",
    "strip_prefix",
    "strip_suffix",
];

/// Members that hand a missing value on as missing, and a found one on as found.
const CARRYING: &[&str] = &[
    "and_then", "as_deref", "as_ref", "cloned", "copied", "filter", "inspect", "map", "or",
    "or_else",
];

/// How a language spells the moment a failure is handled.
struct Handling {
    /// The keyword that opens the block a failure lands in.
    handler: Option<&'static str>,
    /// The language's word for nothing, where a failure is handled by being
    /// compared against it.
    nothing: Option<&'static str>,
    /// Members that turn a failure into a value without reading it.
    discarding: &'static [&'static str],
    /// Commands that cannot fail, which a failed command is answered with
    /// after `||`.
    succeeding: &'static [&'static str],
}

const NOTHING_HANDLED: Handling = Handling {
    handler: None,
    nothing: None,
    discarding: &[],
    succeeding: &[],
};

fn handling(lang: Lang) -> Handling {
    match lang {
        Lang::TypeScript | Lang::JavaScript => Handling {
            handler: Some("catch"),
            ..NOTHING_HANDLED
        },
        Lang::Python => Handling {
            handler: Some("except"),
            ..NOTHING_HANDLED
        },
        // Rust hands a failure back rather than catching it, so what swallows
        // one is a call that turns it into a value with nothing asked.
        Lang::Rust => Handling {
            discarding: &["ok", "unwrap_or_default"],
            ..NOTHING_HANDLED
        },
        Lang::Go => Handling {
            nothing: Some("nil"),
            ..NOTHING_HANDLED
        },
        // The shell has no handler and no error value: a failed command is
        // its exit status, and the line that answers it with a command that
        // always succeeds has made the failure disappear.
        Lang::Bash => Handling {
            succeeding: &["true", ":"],
            ..NOTHING_HANDLED
        },
        Lang::Other => NOTHING_HANDLED,
    }
}

pub fn evaluate(judged: &Judgement) -> Vec<Detection> {
    let mut findings = Vec::new();
    for change in judged.changes {
        let Some(path) = change.diff.new_path.as_deref() else {
            continue;
        };
        if !change.after.is(FileKind::Prod) {
            continue;
        }
        let lang = change.after.lang();
        let mask = change.after.mask();
        let table = handling(lang);
        for (line, _) in change.added() {
            // A failure dropped on purpose says so in a comment, which is what the
            // next action asks for: on the line itself, on the statement the line
            // belongs to, or alone above that statement (#116, #130).
            if let Some(swallowed) = swallowed(&table, lang, mask, line) {
                if !explained(mask, line) {
                    findings.push(finding(path, line, &swallowed));
                }
            }
        }
    }
    findings
}

/// What an added line swallows, or nothing where it swallows nothing.
fn swallowed(table: &Handling, lang: Lang, mask: &Mask, line: u32) -> Option<Swallowed> {
    let code = mask.code(line);
    if let Some(keyword) = table.handler {
        if let Some(word) = words(&code).find(|word| word.text == keyword) {
            if is_hollow(lang, mask, line, characters(&code, word.end)) {
                return Some(Swallowed::handler(keyword));
            }
        }
    }
    if let Some(nothing) = table.nothing {
        if let Some(at) = nothing_check(&code, nothing) {
            if is_hollow(lang, mask, line, characters(&code, at)) {
                return Some(Swallowed::nothing_check(nothing));
            }
        }
    }
    if let Some(word) = words(&code).find(|word| discards(&code, word)) {
        return Some(Swallowed::discarded(word.text));
    }
    if let Some((command, at)) = answered_with_success(&code, table.succeeding) {
        if discards_errors(mask, line, &code[..at]) {
            return Some(Swallowed::succeeded(command));
        }
    }
    let converted = words(&code).find(|word| {
        word.is_member()
            && word.is_called()
            && table.discarding.contains(&word.text)
            && !(word.text == DEFAULTING && defaults_a_lookup(mask, line, &code[..word.start]))
    })?;
    Some(Swallowed::converted(converted.text))
}

/// Whether the chain a default ends is a lookup: read back from the default,
/// every call carries a missing value on until one that looks something up.
/// Anything else on the way, a call that may fail or one that turns a missing
/// value into a failure, and the default may be hiding one.
fn defaults_a_lookup(mask: &Mask, line: u32, before: &str) -> bool {
    let mut chain = String::new();
    for earlier in statement_start(mask, line)..line {
        chain.push_str(&mask.code(earlier));
        chain.push(' ');
    }
    chain.push_str(before);
    let mut rest = chain.as_str();
    while let Some((left, called)) = last_call(rest) {
        if LOOKUPS.contains(&called) {
            return true;
        }
        if !CARRYING.contains(&called) {
            return false;
        }
        rest = left;
    }
    false
}

/// The member call a chain ends on, with what stands in front of it. The chain
/// is read up to a trailing `.`, and one that ends on anything but a call of a
/// member has none.
fn last_call(chain: &str) -> Option<(&str, &str)> {
    let receiver = chain.trim_end().strip_suffix('.')?.trim_end();
    let mut depth = 0_usize;
    let open = receiver.char_indices().rev().find_map(|(at, character)| {
        match character {
            ')' => depth += 1,
            '(' => depth = depth.saturating_sub(1),
            _ => {}
        }
        (depth == 0).then_some(at)
    })?;
    if !receiver.ends_with(')') {
        return None;
    }
    let name = words(&receiver[..open]).last()?;
    let name =
        (name.end == receiver[..open].trim_end().len() && name.is_member()).then_some(name)?;
    Some((&chain[..name.start], name.text))
}

/// Whether a comment says why the line's failure is dropped: one on any line
/// of the statement the line belongs to, or a line just above that statement
/// holding a comment and no code. A chain written over several lines drops its
/// failure on its last line, and its reason sits above its first.
fn explained(mask: &Mask, line: u32) -> bool {
    let said = |at: u32| !mask.comments(at).trim().is_empty();
    let first = statement_start(mask, line);
    (first..=line).any(said)
        || (first > 1 && said(first - 1) && mask.code(first - 1).trim().is_empty())
}

/// The line the statement holding `line` opens on: up through the lines that
/// continue the one above them, a line that opens with `.`, `?`, `)` or `]`, or
/// one under a line left open by a bracket, an `=`, a `.`, an operator or the
/// backslash that carries a shell command onto the next line. A line holding
/// only a comment sits inside the statement it is written in.
fn statement_start(mask: &Mask, line: u32) -> u32 {
    let mut first = line;
    loop {
        let mut above = first.saturating_sub(1);
        while above > 0 && mask.code(above).trim().is_empty() {
            above -= 1;
        }
        if above == 0 {
            return first;
        }
        let here = mask.code(first);
        let opens_on_the_last = here.trim_start().starts_with(['.', '?', ')', ']']);
        // Read with its literals in place: `name="$1"` ends with the string it
        // assigns, and with the string blanked it would seem to end on the `=`.
        let previous = mask.outside_comments(above);
        let left_open = previous
            .trim_end()
            .ends_with(['(', '[', '=', '.', '+', '-', '*', '/', '|', '&', '\\']);
        if !(opens_on_the_last || left_open) {
            return first;
        }
        first = above;
    }
}

/// Whether the block opened at `after` on this line holds nothing that does
/// anything, and says nothing about why.
fn is_hollow(lang: Lang, mask: &Mask, line: u32, after: usize) -> bool {
    let Some(span) = block::block(lang, mask, line, after) else {
        return false;
    };
    if block::is_annotated(mask, span) {
        return false;
    }
    // A handler written on one line shares it with the block it handles, so a
    // braced body is read from the brace this handler opens.
    let body = match lang {
        Lang::Python => block::body(lang, mask, span),
        _ => block::braced_body_at(mask, line, after),
    };
    let Some(body) = body else {
        return false;
    };
    block::does_nothing(&block::statements(&body))
}

/// Where a line tests a failure against the language's word for nothing, as the
/// byte the block after it opens at. A comparison that names no failure, or one
/// that is not an inequality, is the language's ordinary punctuation. A line may
/// hold several comparisons, and the one this rule is about is whichever of them
/// puts a failure on the left and nothing on the right.
fn nothing_check(code: &str, nothing: &str) -> Option<usize> {
    code.match_indices("!=")
        .filter(|(at, _)| {
            code[at + 2..]
                .split_whitespace()
                .next()
                .is_some_and(|word| word.trim_end_matches('{') == nothing)
        })
        .map(|(at, _)| at)
        .find(|at| mentions_failure(&code[..*at]))
}

/// Whether a word is the discard binding taking a failure. The binding has to
/// open a statement of its own, so a `_` standing among the values a call hands
/// back is not this shape; Go spells the assignment with a colon in front of the
/// equals, and both spellings are the same act. An arrow is neither: the arm of
/// a match that takes whatever is left and hands the failure on drops nothing.
fn discards(code: &str, word: &Word<'_>) -> bool {
    if word.text != DISCARD || !matches!(word.before, None | Some(';') | Some('{')) {
        return false;
    }
    if !matches!(word.after, Some('=') | Some(':')) {
        return false;
    }
    code[word.end..]
        .trim_start_matches([':', ' '])
        .strip_prefix('=')
        .is_some_and(|assigned| !assigned.starts_with('>') && mentions_failure(assigned))
}

/// The command that cannot fail which a line answers a failed command with:
/// `|| true` or `|| :`, the whole of what follows the `||` up to the end of
/// the command. `|| truncate` is another command, and one that can fail.
fn answered_with_success(code: &str, succeeding: &[&'static str]) -> Option<(&'static str, usize)> {
    code.match_indices("||").find_map(|(at, _)| {
        let rest = code[at + 2..].trim_start();
        succeeding
            .iter()
            .copied()
            .find(|command| {
                rest.strip_prefix(command).is_some_and(|after| {
                    after.chars().next().is_none_or(|next| {
                        next.is_whitespace() || matches!(next, ';' | ')' | '}' | '&' | '|')
                    })
                })
            })
            .map(|command| (command, at))
    })
}

/// Whether the command a `|| true` answers threw its own error output away
/// first: `2>/dev/null`, `&>/dev/null` or `>/dev/null 2>&1`, anywhere in the
/// statement up to the `||`, the lines it continues from included. Without
/// that, the failure still prints where the person running the script reads
/// it, and the `|| true` only keeps the script going; with it, nothing of the
/// failure is left anywhere.
fn discards_errors(mask: &Mask, line: u32, before: &str) -> bool {
    let mut statement = String::new();
    for earlier in statement_start(mask, line)..line {
        statement.push_str(&mask.code(earlier));
        statement.push(' ');
    }
    statement.push_str(before);
    let squeezed: String = statement.split_whitespace().collect();
    squeezed.contains("2>/dev/null")
        || squeezed.contains("&>/dev/null")
        || squeezed.contains("&>>/dev/null")
        || squeezed.contains("2>&-")
        || (squeezed.contains(">/dev/null") && squeezed.contains("2>&1"))
}

/// How many characters of a line come before a byte offset. A block is counted
/// in characters, because that is what the mask holds.
fn characters(code: &str, at: usize) -> usize {
    code[..at].chars().count()
}

/// A swallowed failure, as it will be put to the reader.
struct Swallowed {
    what: String,
    why: &'static str,
}

impl Swallowed {
    fn handler(keyword: &str) -> Swallowed {
        Swallowed {
            what: format!("a `{keyword}` was added whose block does nothing with the failure."),
            why: "the program learns the call went wrong and carries on as though it had not.",
        }
    }

    fn nothing_check(nothing: &str) -> Swallowed {
        Swallowed {
            what: format!("a failure was tested for and answered with {nothing}."),
            why:
                "the caller is told everything worked, and the failure stops here without a trace.",
        }
    }

    fn discarded(name: &str) -> Swallowed {
        Swallowed {
            what: format!("a failure was assigned to `{name}`, the name for a value nobody reads."),
            why: "the compiler stops asking about the error, and so does everyone else.",
        }
    }

    fn succeeded(command: &str) -> Swallowed {
        Swallowed {
            what: format!("a failed command is answered with `|| {command}`, which always succeeds."),
            why: "the script carries on as though the command had worked, and nobody hears that it did not.",
        }
    }

    fn converted(call: &str) -> Swallowed {
        Swallowed {
            what: format!("`{call}` turns a failure into a value with nothing asked about it."),
            why: "what went wrong is gone by the next line, and the default it left behind reads like a result.",
        }
    }
}

fn finding(path: &str, line: u32, swallowed: &Swallowed) -> Detection {
    Detection {
        stamp: Stamp::Rule,
        path: path.to_string(),
        region: Some(Region {
            start_line: line,
            end_line: line,
        }),
        message: Message {
            what: swallowed.what.clone(),
            why: swallowed.why.to_string(),
            next: "log the failure, wrap it for the caller, hand it on, or say in a comment why it is right to drop it.".to_string(),
        },
        fix: None,
        tally: None,
    }
}
