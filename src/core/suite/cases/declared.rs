//! Declarations handed a table: by a decorator, an `each`, an attribute or a macro.
//!
//! Each language has its own way to write one case and run it for many rows, and
//! each reader here finds one of them and names the table.

use crate::core::block::{self, Block};
use crate::core::classify::Lang;
use crate::core::names::names;
use crate::core::read::TestUnit;
use crate::core::suite::cases::cursor::{
    closing, closing_of, code_from, identifier, next_code, opening, step, At,
};
use crate::core::suite::cases::loops::body_after;
use crate::core::suite::cases::tables::{entries_at, named_entries, runs_over, HOPS};
use crate::core::suite::marker;
use crate::core::syntax::{words, Mask, Word};

/// The names that declare a case where the language spells one as a call. The
/// words that group cases rather than declare one are not here: a suite that
/// holds nothing is not a case.
const CASE_CALLS: &[&str] = &["it", "test", "bench"];

/// The name that groups cases where the language spells a suite as a call. A
/// table handed to a suite runs everything the suite holds once per row.
const SUITE_CALL: &str = "describe";

/// The member a call-declared case or suite is handed a table through.
const EACH: &str = "each";

/// What Python writes in front of a class it is declaring. A table handed to a
/// class runs every test the class holds once per row.
const PYTHON_CLASS: &str = "class";

/// The decorator that hands a Python test its table. Any decorator whose
/// table weeder can count is counted; this is the one that hands a table even
/// where weeder cannot count it.
const PARAMETRIZE: &str = "parametrize";

/// The attribute that hands one parameter of a Rust test a row of values, the
/// test running once for each, crossed with every other row it is handed.
const VALUES_ATTRIBUTE: &str = "values";

/// What Python writes in front of a function it is declaring.
const PYTHON_DECLARATION: &str = "def";

/// What Python writes in front of a declaration or loop that runs as a
/// coroutine.
pub(super) const PYTHON_ASYNC: &str = "async";

/// What a Python test function's name begins with, which is how its runners
/// collect one.
const PYTHON_CASE: &str = "test";

/// The character a decorator opens with.
const DECORATOR: char = '@';

/// What Rust writes in front of a function it is declaring.
const RUST_DECLARATION: &str = "fn";

/// What an attribute opens with.
const ATTRIBUTE: &str = "#[";

/// The attribute that hands a Rust test one row of its table.
const CASE_ATTRIBUTE: &str = "case";

/// What Rust writes in front of a macro it is declaring.
const MACRO_KEYWORD: &str = "macro_rules";

/// The attribute that makes a function a test, whichever runtime wraps it.
const TEST_ATTRIBUTE: &str = "test";

/// A table a decorator hands a declaration: the line the decorator opens on,
/// and the entries, where the file writes them down.
pub(super) type Handed = (u32, Option<usize>);

/// One table, the lines it runs, and how many entries it holds where the file
/// writes them down.
pub(super) struct Driver {
    pub(super) first: u32,
    pub(super) last: u32,
    pub(super) entries: Option<usize>,
}

/// The tables the decorators stacked directly above a declaration hand it, each
/// with the line its decorator opens on: a table written in the decorator, or
/// one it names that the file assigns. A decorator that hands no table weeder
/// can count is left out, unless it is the one that exists to hand a table, and
/// then it is named as a table that cannot be counted.
pub(super) fn decorated(mask: &Mask, line: u32) -> Vec<Handed> {
    let mut found = Vec::new();
    let mut end = line;
    for opened in annotations_above(mask, line, &DECORATOR.to_string()) {
        let entries = decorator_table(mask, opened, end);
        let parametrizes = names(&mask.code(opened))
            .first()
            .is_some_and(|name| name.last() == PARAMETRIZE);
        if entries.is_some() || parametrizes {
            found.push((opened, entries));
        }
        end = opened;
    }
    found
}

/// The entries of the table one decorator, written from one line up to the
/// next, hands the declaration under it.
fn decorator_table(mask: &Mask, opened: u32, end: u32) -> Option<usize> {
    (opened..end)
        .find_map(|at| {
            let column = mask
                .code(at)
                .chars()
                .position(|character| character == '[')?;
            entries_at(Lang::Python, mask, (at, column), HOPS)
        })
        .or_else(|| {
            (opened..end).find_map(|at| {
                let code = mask.code(at);
                words(&code)
                    .filter(|word| !word.is_member() && !word.is_called())
                    .filter(|word| word.after != Some('=') && word.after != Some('.'))
                    .find_map(|word| named_entries(Lang::Python, mask, word.text, opened, HOPS))
            })
        })
}

/// The Python classes a file declares, each with the lines it holds and the
/// tables its decorators hand it. A table handed to a class runs every test it
/// holds once per row.
pub(super) fn classes(mask: &Mask) -> Vec<(Block, Vec<Handed>)> {
    (1..=mask.line_count())
        .filter(|line| declares_a_class(&mask.code(*line)))
        .filter_map(|line| {
            let tables = decorated(mask, line);
            if tables.is_empty() {
                return None;
            }
            block::block(Lang::Python, mask, line, 0).map(|body| (body, tables))
        })
        .collect()
}

/// Whether a line of Python declares a class.
fn declares_a_class(code: &str) -> bool {
    words(code)
        .next()
        .is_some_and(|word| word.text == PYTHON_CLASS)
}

/// The lines the annotations stacked directly above a declaration open on,
/// nearest first. The search walks up from the declaration, closing brackets
/// as it goes, so an annotation written across several lines is followed to
/// the line that opened it, and an ordinary statement above ends the search at
/// once. A comment between two annotations is passed over.
fn annotations_above(mask: &Mask, line: u32, marker: &str) -> Vec<u32> {
    let mut depth = 0_i32;
    let mut found = Vec::new();
    for above in (1..line).rev() {
        let code = mask.code(above);
        for character in code.chars() {
            depth += closing(character) - opening(character);
        }
        if depth > 0 {
            continue;
        }
        if code.trim().is_empty() && !mask.comments(above).trim().is_empty() {
            continue;
        }
        if !code.trim_start().starts_with(marker) {
            break;
        }
        found.push(above);
    }
    found
}

/// The lines declaring a case the reader's shape does not carry: a title given
/// as a name rather than as a literal, a function a decorator stands in front
/// of, a case with a skip, focus or todo marker on it. A declaration the reader
/// did report is left to it.
pub(super) fn unseen(lang: Lang, mask: &Mask, declared: &[&TestUnit]) -> Vec<u32> {
    (1..=mask.line_count())
        .filter(|line| !declared.iter().any(|case| case.start_line == *line))
        .filter(|line| {
            declares_a_case(lang, &mask.code(*line)) || declares_a_marked_case(lang, mask, *line)
        })
        .collect()
}

/// Whether a line declares a case with a marker on it, `it.skip(`, `xit(`. The
/// case is still declared, turned off or focused, and that is T3's finding to
/// make; counted as gone, it was T1's false one too (#74). Only the languages
/// that spell a case as a call lose it from the reader's shape: a decorator, an
/// attribute and a call to the handle leave the declaration where it was.
fn declares_a_marked_case(lang: Lang, mask: &Mask, line: u32) -> bool {
    matches!(lang, Lang::TypeScript | Lang::JavaScript)
        && marker::declares_a_marked_case(&mask.code(line), !mask.literals(line).trim().is_empty())
}

/// Whether a line declares a case, in the grammar of the language that wrote it.
/// A case handed a table through `each` is declared by the line that hands it.
fn declares_a_case(lang: Lang, code: &str) -> bool {
    let spoken: Vec<Word<'_>> = words(code).collect();
    match lang {
        Lang::TypeScript | Lang::JavaScript => {
            spoken.iter().any(|word| {
                CASE_CALLS.contains(&word.text) && word.is_called() && !word.is_member()
            }) || names(code).iter().any(|name| {
                name.segments
                    .first()
                    .is_some_and(|first| CASE_CALLS.contains(first))
                    && name.segments.len() > 1
                    && name.last() == EACH
            })
        }
        Lang::Python => {
            spoken
                .first()
                .is_some_and(|word| word.text == PYTHON_DECLARATION)
                && spoken.get(1).is_some_and(|word| {
                    word.text == PYTHON_CASE || word.text.starts_with(&format!("{PYTHON_CASE}_"))
                })
        }
        Lang::Rust | Lang::Go | Lang::Bash | Lang::Other => false,
    }
}

/// The Python functions and classes a decorator hands a table, each running
/// its body once per entry, and a class every test it holds.
pub(super) fn decorated_declarations(mask: &Mask) -> Vec<Driver> {
    let mut found = Vec::new();
    for line in 1..=mask.line_count() {
        let code = mask.code(line);
        let spoken: Vec<Word<'_>> = words(&code).collect();
        let declares = match spoken.first() {
            Some(word) if word.text == PYTHON_DECLARATION || word.text == PYTHON_CLASS => true,
            Some(word) if word.text == PYTHON_ASYNC => spoken
                .get(1)
                .is_some_and(|word| word.text == PYTHON_DECLARATION),
            _ => false,
        };
        if !declares {
            continue;
        }
        let tables = decorated(mask, line);
        if tables.is_empty() {
            continue;
        }
        let Some(body) = block::block(Lang::Python, mask, line, 0) else {
            continue;
        };
        found.extend(tables.into_iter().map(|(_, entries)| Driver {
            first: line,
            last: body.last,
            entries,
        }));
    }
    found
}

/// The cases and suites a table is handed to through `each`, each running what
/// it holds once per row. A table written as a tagged template is rows of text
/// weeder does not split, so its entries are not counted.
pub(super) fn each_tables(lang: Lang, mask: &Mask) -> Vec<Driver> {
    let mut found = Vec::new();
    for line in 1..=mask.line_count() {
        let code = mask.code(line);
        for name in names(&code) {
            let declares = name
                .segments
                .first()
                .is_some_and(|first| CASE_CALLS.contains(first) || *first == SUITE_CALL);
            if name.segments.len() < 2 || !declares || name.last() != EACH {
                continue;
            }
            let after = (line, code[..name.end].chars().count());
            let (entries, end) = match next_code(mask, after) {
                Some((open, '(')) => match closing_of(mask, open) {
                    Some(close) => (runs_over(lang, mask, step(open), HOPS).0, step(close)),
                    None => continue,
                },
                _ => (None, after),
            };
            let last = match next_code(mask, end) {
                Some((open, '(')) => closing_of(mask, open).map_or(end.0, |close| close.0),
                _ => end.0,
            };
            found.push(Driver {
                first: line,
                last,
                entries,
            });
        }
    }
    found
}

/// The Rust functions handed their rows one attribute at a time, each running
/// its body once per row, and once more for every value of every parameter
/// handed a row of values, which the rows are crossed with.
pub(super) fn case_attributes(mask: &Mask) -> Vec<Driver> {
    let mut found = Vec::new();
    for line in 1..=mask.line_count() {
        let code = mask.code(line);
        let Some(keyword) =
            words(&code).find(|word| word.text == RUST_DECLARATION && !word.is_member())
        else {
            continue;
        };
        let rows = annotations_above(mask, line, ATTRIBUTE)
            .into_iter()
            .filter(|above| is_case_attribute(&mask.code(*above)))
            .count();
        let after = (line, code[..keyword.end].chars().count());
        let values = value_rows(mask, after);
        if rows == 0 && values.is_empty() {
            continue;
        }
        let entries = values.into_iter().try_fold(rows.max(1), |total, row| {
            row.map(|entries| total.saturating_mul(entries))
        });
        if let Some(last) = body_after(Lang::Rust, mask, after) {
            found.push(Driver {
                first: line,
                last,
                entries,
            });
        }
    }
    found
}

/// The entries of every row of values the parameters of a Rust function are
/// handed, `#[values(…)]`, read from the place after its `fn` to the end of its
/// parameter list.
fn value_rows(mask: &Mask, from: At) -> Vec<Option<usize>> {
    let Some((open, _)) = code_from(mask, from).find(|(_, character)| *character == '(') else {
        return Vec::new();
    };
    let Some(close) = closing_of(mask, open) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let mut at = step(open);
    while let Some((place, character)) = next_code(mask, at) {
        if place.0 > close.0 || (place.0 == close.0 && place.1 >= close.1) {
            break;
        }
        at = step(place);
        if character != '#' {
            continue;
        }
        let Some((bracket, '[')) = next_code(mask, at) else {
            continue;
        };
        let Some((name, _)) = next_code(mask, step(bracket)) else {
            continue;
        };
        let (word, end) = identifier(mask, name);
        if word != VALUES_ATTRIBUTE {
            continue;
        }
        if let Some((list, '(')) = next_code(mask, (name.0, end)) {
            found.push(entries_at(Lang::Rust, mask, list, HOPS));
        }
    }
    found
}

/// Whether a line opens the attribute that hands a test one row: `#[case]`,
/// `#[case(…)]`, or a row given a name of its own.
fn is_case_attribute(code: &str) -> bool {
    let Some(inside) = code.trim_start().strip_prefix(ATTRIBUTE) else {
        return false;
    };
    let path = inside.split(['(', ']']).next().unwrap_or(inside).trim();
    let segments: Vec<&str> = path.split("::").collect();
    segments.first() == Some(&CASE_ATTRIBUTE) || segments.last() == Some(&CASE_ATTRIBUTE)
}

/// The bodies of the macros that write tests, each running once per entry of
/// every invocation.
pub(super) fn macro_bodies(mask: &Mask) -> Vec<Driver> {
    test_macros(mask)
        .into_iter()
        .map(|(name, body)| {
            let entries = invocations(mask, &name, &body).into_iter().try_fold(
                0_usize,
                |total, (line, column)| {
                    entries_at(Lang::Rust, mask, (line, column), HOPS)
                        .map(|entries| total.saturating_add(entries))
                },
            );
            Driver {
                first: body.first,
                last: body.last,
                entries,
            }
        })
        .collect()
}

/// How many cases the Rust functions handed their rows one attribute at a time
/// generate beyond what the reader already counted: one per row. The reader may
/// report such a function as the one case it is written as, or not at all.
pub(super) fn row_generated(lang: Lang, mask: &Mask, declared: &[&TestUnit]) -> usize {
    if lang != Lang::Rust {
        return 0;
    }
    case_attributes(mask)
        .iter()
        .map(|table| {
            let rows = table.entries.unwrap_or(1);
            let counted = declared
                .iter()
                .any(|case| case.start_line <= table.first && table.first <= case.end_line);
            if counted {
                rows.saturating_sub(1)
            } else {
                rows
            }
        })
        .fold(0, usize::saturating_add)
}

/// How many cases the macros a file declares generate: one per entry of every
/// invocation of a macro whose body carries a test attribute.
pub(super) fn macro_generated(lang: Lang, mask: &Mask) -> usize {
    if lang != Lang::Rust {
        return 0;
    }
    let mut total = 0;
    for (name, body) in test_macros(mask) {
        for (line, column) in invocations(mask, &name, &body) {
            total += entries_at(Lang::Rust, mask, (line, column), HOPS).unwrap_or(1);
        }
    }
    total
}

/// The macros a file declares that write tests, each with the lines its
/// declaration occupies.
fn test_macros(mask: &Mask) -> Vec<(String, Block)> {
    let mut found = Vec::new();
    for at in 1..=mask.line_count() {
        let code = mask.code(at);
        let spoken: Vec<Word<'_>> = words(&code).collect();
        let Some(index) = spoken
            .iter()
            .position(|word| word.text == MACRO_KEYWORD && word.after == Some('!'))
        else {
            continue;
        };
        let Some(name) = spoken.get(index + 1) else {
            continue;
        };
        let after = code[..name.end].chars().count();
        let Some(body) = block::block(Lang::Rust, mask, at, after) else {
            continue;
        };
        if (body.first..=body.last).any(|line| is_test_attribute(&mask.code(line))) {
            found.push((name.text.to_string(), body));
        }
    }
    found
}

/// Whether a line is the attribute that makes a function a test: `#[test]`, and
/// the runtimes that wrap it.
fn is_test_attribute(code: &str) -> bool {
    let Some(inside) = code
        .trim()
        .strip_prefix(ATTRIBUTE)
        .and_then(|rest| rest.strip_suffix(']'))
    else {
        return false;
    };
    let path = inside.split('(').next().unwrap_or(inside).trim();
    path.rsplit("::").next().unwrap_or(path) == TEST_ATTRIBUTE
}

/// Where a macro is invoked, and the column its entries open at. The lines the
/// macro was declared on are not an invocation of it.
fn invocations(mask: &Mask, name: &str, body: &Block) -> Vec<(u32, usize)> {
    let mut found = Vec::new();
    for at in 1..=mask.line_count() {
        if body.first <= at && at <= body.last {
            continue;
        }
        let code = mask.code(at);
        for word in words(&code) {
            if word.text != name || word.after != Some('!') {
                continue;
            }
            let after = code[..word.end].chars().count();
            if let Some(column) = code
                .chars()
                .enumerate()
                .skip(after)
                .find(|(_, character)| opening(*character) == 1)
                .map(|(column, _)| column)
            {
                found.push((at, column));
            }
        }
    }
    found
}
