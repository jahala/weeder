//! Walking a file's code one character at a time.
//!
//! Everything here reads the syntax mask's code view, where a literal and a
//! comment are blank, so a comma in a string never ends an entry and a brace in a
//! comment never opens a table.

use crate::core::syntax::{is_identifier, Mask};

/// A place in a file: a 1-based line, and a column counted in characters.
pub(super) type At = (u32, usize);

/// A line as the code view reads it, with each character of a literal standing
/// as a mark that is neither a bracket nor a comma: something written, whose
/// punctuation is not the program's.
pub(super) fn substance(mask: &Mask, line: u32) -> Vec<char> {
    mask.code(line)
        .chars()
        .zip(mask.literals(line).chars())
        .map(
            |(code, literal)| {
                if literal.is_whitespace() {
                    code
                } else {
                    '"'
                }
            },
        )
        .collect()
}

/// Where the bracket opening at a place closes.
pub(super) fn closing_of(mask: &Mask, open: At) -> Option<At> {
    let mut depth = 0_i32;
    for (at, character) in code_from(mask, open) {
        depth += opening(character) - closing(character);
        if depth <= 0 {
            return (closing(character) == 1).then_some(at);
        }
    }
    None
}

/// The first code character from a place onward that is not a space, and where
/// it sits. A literal or a comment is blank in the code view, so this passes
/// over them too.
pub(super) fn next_code(mask: &Mask, from: At) -> Option<(At, char)> {
    code_from(mask, from).find(|(_, character)| !character.is_whitespace())
}

/// The code character at a place.
pub(super) fn char_at(mask: &Mask, at: At) -> Option<char> {
    mask.code(at.0).chars().nth(at.1)
}

/// The identifier starting at a place, and the column it ends at.
pub(super) fn identifier(mask: &Mask, at: At) -> (String, usize) {
    let word: String = mask
        .code(at.0)
        .chars()
        .skip(at.1)
        .take_while(|character| is_identifier(*character))
        .collect();
    let end = at.1 + word.chars().count();
    (word, end)
}

/// Every code character from a place onward, line after line, with where each
/// one sits.
pub(super) fn code_from(mask: &Mask, from: At) -> impl Iterator<Item = (At, char)> + '_ {
    (from.0..=mask.line_count()).flat_map(move |line| {
        let start = if line == from.0 { from.1 } else { 0 };
        let characters: Vec<char> = mask.code(line).chars().collect();
        characters
            .into_iter()
            .enumerate()
            .skip(start)
            .map(move |(column, character)| ((line, column), character))
    })
}

/// The place one character on.
pub(super) fn step(at: At) -> At {
    (at.0, at.1 + 1)
}

/// 1 for a character that opens a bracket, 0 for everything else.
pub(in crate::core::suite) fn opening(character: char) -> i32 {
    i32::from(matches!(character, '(' | '[' | '{'))
}

/// 1 for a character that closes a bracket, 0 for everything else.
pub(in crate::core::suite) fn closing(character: char) -> i32 {
    i32::from(matches!(character, ')' | ']' | '}'))
}
