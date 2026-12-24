//! How many entries a table holds, where the file writes them down.
//!
//! A table is a literal, a name assigned one, one spread into another, or one
//! mapped on its way in. Where a step drops rows or the entries are not written
//! here, the answer is that nobody can say.

use crate::core::classify::Lang;
use crate::core::suite::cases::cursor::{
    char_at, closing, closing_of, identifier, next_code, opening, step, substance, At,
};
use crate::core::syntax::{is_identifier, words, Mask};

/// The methods that walk a collection without changing how many entries it
/// has. A loop over anything else a call hands back runs a number of times
/// weeder cannot read off the file.
const WALKS: &[&str] = &[
    "iter",
    "into_iter",
    "iter_mut",
    "copied",
    "cloned",
    "enumerate",
    "items",
    "keys",
    "values",
    "entries",
    "map",
];

/// What JavaScript and TypeScript write in front of an entry that spreads
/// another table into the one being written. Python writes a star, which
/// [`runs_over`] already reads past.
const SPREAD: &str = "...";

/// How many names weeder follows from one to the next before it stops. A table
/// is given a name once, and a name given another name is rare; the bound is
/// what keeps a file that assigns names to each other in a ring from being
/// followed round it forever.
pub(super) const HOPS: usize = 4;

/// The adapters a loop may walk a table through and still run once for each of
/// its entries: the ways of reaching the entries, numbering them, reversing
/// them or reshaping each one.
const KEEPS_EVERY_ROW: &[&str] = &[
    "iter",
    "into_iter",
    "iter_mut",
    "enumerate",
    "rev",
    "copied",
    "cloned",
    "map",
    "entries",
    "keys",
    "values",
    "items",
];

/// Where a table a loop walks is followed by a slice, or by an adapter that can
/// leave rows out or add some (`filter`, `take`, `skip`, `flat_map`), the end of
/// all of it: the loop runs some number of times the table's own count does not
/// say. `None` where nothing follows but adapters that keep every row.
pub(super) fn leaves_rows_out(mask: &Mask, from: At) -> Option<At> {
    let mut at = from;
    let mut changed = false;
    loop {
        let Some((place, character)) = next_code(mask, at) else {
            return changed.then_some(at);
        };
        match character {
            '[' => {
                let close = closing_of(mask, place)?;
                changed = true;
                at = step(close);
            }
            '.' => {
                let Some((name_at, first)) = next_code(mask, step(place)) else {
                    return changed.then_some(at);
                };
                if !is_identifier(first) {
                    return changed.then_some(at);
                }
                let (name, end) = identifier(mask, name_at);
                changed |= !KEEPS_EVERY_ROW.contains(&name.as_str());
                at = (name_at.0, end);
                if let Some((open, '(')) = next_code(mask, at) {
                    at = step(closing_of(mask, open)?);
                }
            }
            _ => return changed.then_some(at),
        }
    }
}

/// What an expression runs over, read from where it starts: how many entries
/// it holds where the file writes them down, and where the expression ends.
pub(super) fn runs_over(lang: Lang, mask: &Mask, from: At, hops: usize) -> (Option<usize>, At) {
    let mut from = from;
    loop {
        let Some((at, first)) = next_code(mask, from) else {
            return (None, from);
        };
        return match first {
            // A borrow or a dereference runs over what it reaches.
            '&' | '*' => {
                from = step(at);
                continue;
            }
            // Go writes no bracket without a type, so one opens a composite.
            '[' if lang == Lang::Go => composite(lang, mask, at, hops),
            '(' | '[' | '{' => group(lang, mask, at, hops),
            character if is_identifier(character) => chain(lang, mask, at, hops),
            _ => (None, at),
        };
    }
}

/// The entries of the bracketed group opening at a place, and where it ends.
fn group(lang: Lang, mask: &Mask, at: At, hops: usize) -> (Option<usize>, At) {
    match closing_of(mask, at) {
        Some(close) => (entries_at(lang, mask, at, hops), step(close)),
        None => (None, at),
    }
}

/// The entries of a Go composite literal: a type, then the table in braces. A
/// struct or interface type brings braces of its own, which open no table.
fn composite(lang: Lang, mask: &Mask, from: At, hops: usize) -> (Option<usize>, At) {
    let mut at = from;
    loop {
        let Some((place, character)) = next_code(mask, at) else {
            return (None, at);
        };
        match character {
            '[' => match closing_of(mask, place) {
                Some(close) => at = step(close),
                None => return (None, place),
            },
            '*' | '.' => at = step(place),
            '{' => return group(lang, mask, place, hops),
            character if is_identifier(character) => {
                let (word, end) = identifier(mask, place);
                at = (place.0, end);
                if word == "struct" || word == "interface" {
                    let Some((open, '{')) = next_code(mask, at) else {
                        return (None, at);
                    };
                    match closing_of(mask, open) {
                        Some(close) => at = step(close),
                        None => return (None, open),
                    }
                }
            }
            _ => return (None, place),
        }
    }
}

/// The entries of the table a chain of names reaches: the name it starts from,
/// followed through its fields, and walked by methods that keep its length. A
/// chain that starts with a call, or passes through any other, runs over
/// something only running it would count.
fn chain(lang: Lang, mask: &Mask, from: At, hops: usize) -> (Option<usize>, At) {
    let mut at = from;
    let mut name: Option<String> = None;
    let mut counted = true;
    let mut called = false;
    loop {
        let (word, end) = identifier(mask, at);
        let mut next = next_code(mask, (at.0, end));
        match next {
            // A macro hands its own brackets the table.
            Some((bang, '!')) if lang == Lang::Rust && name.is_none() => {
                return match next_code(mask, step(bang)) {
                    Some((open, '(' | '[' | '{')) => group(lang, mask, open, hops),
                    _ => (None, step(bang)),
                };
            }
            Some((_, '[')) if lang == Lang::Go && word == "map" && name.is_none() => {
                return composite(lang, mask, at, hops);
            }
            Some((open, '(')) => {
                if name.is_none() || !WALKS.contains(&word.as_str()) {
                    counted = false;
                }
                called = true;
                let Some(close) = closing_of(mask, open) else {
                    return (None, open);
                };
                next = next_code(mask, step(close));
            }
            _ if called => counted = false,
            _ => name = Some(word),
        }
        let joined = match next {
            Some((dot, '.')) => Some(step(dot)),
            Some((colon, ':')) if char_at(mask, step(colon)) == Some(':') => {
                Some(step(step(colon)))
            }
            _ => None,
        };
        let Some(onward) = joined.and_then(|place| next_code(mask, place)) else {
            let end = next.map_or((at.0, end), |(place, _)| place);
            let entries = match (counted, name) {
                (true, Some(name)) => named_entries(lang, mask, &name, from.0, hops),
                _ => None,
            };
            return (entries, end);
        };
        if !is_identifier(onward.1) {
            return (None, onward.0);
        }
        at = onward.0;
    }
}

/// The entries of the table a name was given, where the statement that assigns
/// it gives it one: the nearest above the line that reads it, or, for a
/// constant a file declares after the code that reads it, the first below.
pub(super) fn named_entries(
    lang: Lang,
    mask: &Mask,
    name: &str,
    reader: u32,
    hops: usize,
) -> Option<usize> {
    let hops = hops.checked_sub(1)?;
    let assigned = |line: u32| assigned_at(&mask.code(line), name).map(|value| (line, value));
    let (line, value) = (1..reader)
        .rev()
        .find_map(assigned)
        .or_else(|| (reader.saturating_add(1)..=mask.line_count()).find_map(assigned))?;
    runs_over(lang, mask, (line, value), hops).0
}

/// Where the value begins on a line that assigns `name`: past the operator that
/// joins the two. A line that only mentions the name assigns nothing.
pub(crate) fn assigned_at(code: &str, name: &str) -> Option<usize> {
    let word = words(code)
        .into_iter()
        .find(|word| word.text == name && !word.is_member())?;
    let characters: Vec<char> = code.chars().collect();
    let mut depth = 0_i32;
    let mut column = code[..word.end].chars().count();
    while let Some(character) = characters.get(column).copied() {
        // A comparison joins nothing, nor does an arrow, and a type written
        // between the name and the operator brings brackets of its own.
        let compares = matches!(characters.get(column + 1), Some('=' | '>'))
            || matches!(
                column.checked_sub(1).and_then(|at| characters.get(at)),
                Some('=' | '!' | '<' | '>')
            );
        if character == '=' && depth == 0 && !compares {
            return Some(column + 1);
        }
        depth += opening(character) - closing(character);
        column += 1;
    }
    None
}

/// How many entries the bracketed group opening at a column holds: the things
/// separated by the commas written at the depth the bracket opened. A comma
/// closing the last entry ends it rather than opening another, and a group with
/// nothing in it holds nothing. A literal is an entry like any other, though the
/// code view blanks it.
///
/// An entry that spreads another table into this one stands for the entries
/// of that table, where they can be counted; where they cannot, neither can
/// this table's.
pub(super) fn entries_at(lang: Lang, mask: &Mask, open: At, hops: usize) -> Option<usize> {
    let (line, column) = open;
    if opening(mask.code(line).chars().nth(column)?) != 1 {
        return None;
    }
    let mut depth = 0_i32;
    let mut starts: Vec<At> = Vec::new();
    let mut expecting = true;
    for at in line..=mask.line_count() {
        let start = if at == line { column } else { 0 };
        for (index, character) in substance(mask, at).into_iter().enumerate().skip(start) {
            let opens = opening(character) == 1;
            let closes = closing(character) == 1;
            if closes && depth == 1 {
                return starts.into_iter().try_fold(0_usize, |total, entry| {
                    spread(lang, mask, entry, hops).map(|entries| total.saturating_add(entries))
                });
            }
            depth += opening(character) - closing(character);
            if character == ',' && depth == 1 {
                expecting = true;
            } else if !character.is_whitespace() && !(opens && depth == 1) && expecting {
                starts.push((at, index));
                expecting = false;
            }
        }
    }
    None
}

/// How many entries one entry of a table stands for: itself, or, where it
/// spreads another table into this one, the entries of that table.
fn spread(lang: Lang, mask: &Mask, entry: At, hops: usize) -> Option<usize> {
    let code: Vec<char> = mask.code(entry.0).chars().skip(entry.1).collect();
    match lang {
        Lang::TypeScript | Lang::JavaScript
            if code.iter().take(SPREAD.len()).copied().eq(SPREAD.chars()) =>
        {
            runs_over(lang, mask, (entry.0, entry.1 + SPREAD.len()), hops).0
        }
        Lang::Python if code.first() == Some(&'*') => runs_over(lang, mask, entry, hops).0,
        _ => Some(1),
    }
}
