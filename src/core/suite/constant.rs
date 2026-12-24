//! Claims that cannot fail: an assertion about a value the line itself writes.
//!
//! `expect(true).toBe(true)` counts as an assertion wherever assertions are
//! counted, and it holds nothing. A line is read as one of these only where
//! every value it claims about is written on it and the claim is true as
//! written, so a line that says `false` to fail when it is reached stays the
//! claim it is.

use crate::core::classify::Lang;
use crate::core::names::{names, parts, Name};
use crate::core::suite::vocab::Suite;
use crate::core::syntax::Mask;

/// The words for a truth, and the words for its absence.
const TRUE: &[&str] = &["true", "True"];
const FALSE: &[&str] = &["false", "False", "None", "null", "undefined", "nil"];

/// The parts of a matcher's name that make a claim fail where it would hold,
/// or that make it fail outright.
const REFUSING: &[&str] = &[
    "error",
    "fail",
    "failure",
    "false",
    "falsy",
    "fatal",
    "ne",
    "nil",
    "none",
    "not",
    "null",
    "raise",
    "raises",
    "throw",
    "throws",
    "undefined",
    "unreachable",
];

/// Whether every assertion the 1-based line makes is one that cannot fail.
#[must_use]
pub fn cannot_fail(suite: &Suite, lang: Lang, mask: &Mask, line: u32) -> bool {
    let code = mask.code(line);
    if lang == Lang::Python && is_excused_by_true(&code) {
        return true;
    }
    let asserting = suite.asserting(&code);
    let Some(first) = asserting.first() else {
        return false;
    };
    // A claim that opens a bracket another line closes is not all here.
    let depth = code
        .chars()
        .fold(0_i32, |depth, character| match character {
            '(' | '[' | '{' => depth + 1,
            ')' | ']' | '}' => depth - 1,
            _ => depth,
        });
    if depth != 0 || code.contains(['<', '>']) || code.contains("!=") {
        return false;
    }
    let spoken = names(&code);
    let refuses = |name: &Name<'_>| {
        name.segments
            .iter()
            .flat_map(|segment| parts(segment))
            .any(|part| REFUSING.contains(&part.as_str()))
    };
    let computed = |name: &Name<'_>| {
        let word = name.text;
        !(TRUE.contains(&word)
            || word.starts_with(|character: char| character.is_ascii_digit())
            || asserting.iter().any(|claim| claim.start == name.start)
            || suite.is_handle(word))
    };
    if spoken.iter().any(|name| {
        FALSE.contains(&name.text) || refuses(name) || computed(name) && !is_matcher(&code, name)
    }) {
        return false;
    }
    let values = values(mask, line, first.end);
    match values.as_slice() {
        [first, ..] if TRUE.contains(&first.as_str()) => true,
        [first, second, ..] => first == second,
        _ => false,
    }
}

/// Whether a name is a matcher hung on what an assertion returned, as `toBe` is
/// in `expect(1).toBe(1)`: it is called, and what stands before its `.` closes
/// a bracket.
fn is_matcher(code: &str, name: &Name<'_>) -> bool {
    let before = code[..name.start].trim_end();
    let before = before.strip_suffix('.').unwrap_or(before).trim_end();
    name.is_called() && before.ends_with(')')
}

/// Whether a Python assertion ends in an `or True` that stands outside every
/// bracket, which makes whatever comes before it say nothing.
fn is_excused_by_true(code: &str) -> bool {
    let Some(claim) = code.trim().strip_prefix("assert ") else {
        return false;
    };
    let mut depth = 0_i32;
    let mut end = claim.len();
    for (at, character) in claim.char_indices() {
        match character {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            // What follows is the message.
            ',' if depth == 0 => {
                end = at;
                break;
            }
            _ => {}
        }
    }
    depth == 0 && claim[..end].trim_end().ends_with(" or True")
}

/// The values written on a line from a byte onward, in order: its literals, its
/// numbers and its truths.
fn values(mask: &Mask, line: u32, from: usize) -> Vec<String> {
    let code = mask.code(line);
    let from = code[..from].chars().count();
    let mut found: Vec<(usize, String)> = mask
        .literal_runs(line)
        .into_iter()
        .filter(|literal| literal.start >= from)
        .map(|literal| (literal.start, literal.text.to_string()))
        .collect();
    let characters: Vec<char> = code.chars().collect();
    let mut at = from;
    while at < characters.len() {
        if !characters[at].is_alphanumeric() {
            at += 1;
            continue;
        }
        let word: String = characters[at..]
            .iter()
            .take_while(|character| character.is_alphanumeric() || matches!(character, '_' | '.'))
            .collect();
        if word.starts_with(|character: char| character.is_ascii_digit())
            || TRUE.contains(&word.as_str())
        {
            found.push((at, word.clone()));
        }
        at += word.chars().count();
    }
    found.sort_by_key(|(at, _)| *at);
    found.into_iter().map(|(_, value)| value).collect()
}
