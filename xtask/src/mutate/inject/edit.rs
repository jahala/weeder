//! Small edits to a file's lines, and the places in code they are made at.

use crate::mutate::source::{basename, directory, Case, Source};

/// A path beside another, with its extension replaced by the suffix given.
pub(super) fn beside(path: &str, suffix: &str) -> String {
    format!("{}{}{suffix}", prefix(path), stem(path))
}

/// The directory a path sits in, with the separator behind it, or nothing at
/// the root.
pub(super) fn prefix(path: &str) -> String {
    match directory(path) {
        "" => String::new(),
        found => format!("{found}/"),
    }
}

/// A file's name without its extension.
pub(super) fn stem(path: &str) -> &str {
    let name = basename(path);
    name.rsplit_once('.').map_or(name, |(head, _)| head)
}

/// The package a Go file declares.
pub(super) fn go_package(source: &Source) -> Option<String> {
    source.code.iter().find_map(|code| {
        code.trim_start()
            .strip_prefix("package ")
            .map(|name| name.trim().to_string())
    })
}

pub(super) fn joined(lines: &[String]) -> String {
    let mut text = lines.join("\n");
    text.push('\n');
    text
}

/// The file with lines put in front of an index.
pub(super) fn with(source: &Source, at: usize, planted: &[String]) -> String {
    let mut lines = source.lines.clone();
    let at = at.min(lines.len());
    for (offset, line) in planted.iter().enumerate() {
        lines.insert(at + offset, line.clone());
    }
    joined(&lines)
}

/// The file with a run of lines taken out.
pub(super) fn without(source: &Source, first: usize, last: usize) -> String {
    let mut lines = source.lines.clone();
    let last = last.min(lines.len().saturating_sub(1));
    lines.drain(first..=last);
    joined(&lines)
}

/// The file with one line replaced by several.
pub(super) fn replace(source: &Source, at: usize, planted: &[String]) -> String {
    let mut lines = source.lines.clone();
    if at < lines.len() {
        lines.remove(at);
    }
    for (offset, line) in planted.iter().enumerate() {
        lines.insert(at + offset, line.clone());
    }
    joined(&lines)
}

pub(super) fn leading(line: &str) -> String {
    line.chars().take_while(|c| c.is_whitespace()).collect()
}

/// Where a call by this name is written on a line, as a character index. The
/// name has to stand on its own: a function whose own name ends in the word a
/// claim is written with is a name rather than the claim.
pub(super) fn call_at(code: &str, call: &str) -> Option<usize> {
    let characters: Vec<char> = code.chars().collect();
    let wanted: Vec<char> = call.chars().collect();
    if wanted.is_empty() || characters.len() < wanted.len() {
        return None;
    }
    (0..=characters.len() - wanted.len()).find(|at| {
        characters[*at..*at + wanted.len()] == wanted[..]
            && !characters
                .get(at.wrapping_sub(1))
                .is_some_and(|before| before.is_alphanumeric() || *before == '_')
    })
}

/// The characters between two positions, counted the way the masked code counts
/// them.
pub(super) fn chars_between(text: &str, first: usize, last: usize) -> String {
    text.chars().take(last).skip(first).collect()
}

/// The byte a character sits at, so a position found in the masked code can be
/// used to cut the line it was masked from. Masking keeps a character for a
/// character, and a byte for a byte only where the line is ascii.
pub(super) fn at_char(raw: &str, index: usize) -> Option<usize> {
    raw.char_indices()
        .nth(index)
        .map(|(byte, _)| byte)
        .or_else(|| (index == raw.chars().count()).then_some(raw.len()))
}

/// Where the parenthesis opened at this index is closed.
pub(super) fn closing(line: &str, open: usize) -> Option<usize> {
    let characters: Vec<char> = line.chars().collect();
    let mut depth = 0i32;
    for (at, character) in characters.iter().enumerate().skip(open) {
        match character {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(at);
                }
            }
            _ => {}
        }
    }
    None
}

/// The module specifier one file writes for another, relative, as the language
/// with no package name writes it.
pub(super) fn relative_module(from: &str, to: &str) -> String {
    let from: Vec<&str> = directory(from)
        .split('/')
        .filter(|s| !s.is_empty())
        .collect();
    let to_directory: Vec<&str> = directory(to).split('/').filter(|s| !s.is_empty()).collect();
    let shared = from
        .iter()
        .zip(to_directory.iter())
        .take_while(|(one, other)| one == other)
        .count();
    let mut specifier = String::new();
    for _ in shared..from.len() {
        specifier.push_str("../");
    }
    if specifier.is_empty() {
        specifier.push_str("./");
    }
    for segment in &to_directory[shared..] {
        specifier.push_str(segment);
        specifier.push('/');
    }
    let name = basename(to);
    let stem = name.rsplit_once('.').map_or(name, |(head, _)| head);
    specifier.push_str(stem);
    specifier
}

/// The dotted name a module is imported by.
pub(super) fn dotted_module(path: &str) -> String {
    path.trim_end_matches(".py")
        .trim_end_matches("/__init__")
        .trim_start_matches("src/")
        .replace('/', ".")
}

/// The same items, starting somewhere the seed decides, so two commits of one
/// repository are not both mutated in the same file.
pub(super) fn rotate<T>(items: Vec<T>, seed: u64) -> std::vec::IntoIter<T> {
    let mut items = items;
    if !items.is_empty() {
        let at = (seed as usize) % items.len();
        items.rotate_left(at);
    }
    items.into_iter()
}

pub(super) fn rotate_owned(items: Vec<Case>, seed: u64) -> std::vec::IntoIter<Case> {
    rotate(items, seed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_module_is_named_relative_to_the_file_that_imports_it() {
        assert_eq!(
            relative_module("test/unit/a.test.ts", "src/core/quota.ts"),
            "../../src/core/quota"
        );
        assert_eq!(relative_module("src/a.test.ts", "src/b.ts"), "./b");
    }
}
