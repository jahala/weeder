//! The names a line of code spells: each with what it hangs off and whether it is
//! called, and the words one identifier is made of.

use crate::core::suite::vocab::same_word;
use crate::core::syntax::is_identifier;

/// One name as a line writes it: the segments of a path spelled with `.` or
/// `::`, and what follows the last of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Name<'a> {
    /// The path as it is written.
    pub text: &'a str,
    /// Its segments, in order.
    pub segments: Vec<&'a str>,
    /// Where the path begins in the line, in bytes.
    pub start: usize,
    /// Where it ends.
    pub end: usize,
    /// The nearest character after the name that is not a space.
    pub after: Option<char>,
}

impl<'a> Name<'a> {
    /// The last segment: the thing named, whatever it was reached through.
    #[must_use]
    pub fn last(&self) -> &'a str {
        self.segments.last().copied().unwrap_or_default()
    }

    /// What the last segment was reached through, where it was reached through
    /// anything.
    #[must_use]
    pub fn receiver(&self) -> Option<&'a str> {
        self.segments
            .len()
            .checked_sub(2)
            .and_then(|index| self.segments.get(index).copied())
    }

    /// Whether the name is called.
    #[must_use]
    pub fn is_called(&self) -> bool {
        self.after == Some('(')
    }

    /// Whether the name is a macro: Rust's way of calling something that is not
    /// a function.
    #[must_use]
    pub fn is_macro(&self) -> bool {
        self.after == Some('!')
    }

    /// Whether the name names a type or a value the language capitalises, an
    /// error kind, a sentinel, a class. Every language weeder reads writes those
    /// with a capital and its ordinary bindings without one.
    #[must_use]
    pub fn is_capitalised(&self) -> bool {
        self.segments
            .iter()
            .any(|segment| segment.starts_with(char::is_uppercase))
    }
}

/// The names a line writes, each one whole.
#[must_use]
pub fn names(line: &str) -> Vec<Name<'_>> {
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut start: Option<usize> = None;
    for (index, character) in line.char_indices() {
        if is_identifier(character) {
            start.get_or_insert(index);
        } else if let Some(from) = start.take() {
            spans.push((from, index));
        }
    }
    if let Some(from) = start {
        spans.push((from, line.len()));
    }

    let mut found: Vec<Name<'_>> = Vec::new();
    for (from, to) in spans {
        let joined = found
            .last()
            .is_some_and(|last| matches!(&line[last.end..from], "." | "::"));
        match found.last_mut() {
            Some(last) if joined => {
                last.segments.push(&line[from..to]);
                last.end = to;
                last.text = &line[last.start..to];
            }
            _ => found.push(Name {
                text: &line[from..to],
                segments: vec![&line[from..to]],
                start: from,
                end: to,
                after: None,
            }),
        }
    }
    for name in &mut found {
        name.after = line[name.end..].chars().find(|c| !c.is_whitespace());
    }
    found
}

/// An identifier as the words it is built from, lower-cased: `toBeCloseTo` is
/// four words, `from_millis` is two, `Abs` is one. This is how a rule asks what
/// a name is about without knowing which framework wrote it.
#[must_use]
pub fn parts(identifier: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    for character in identifier.chars() {
        let breaks = character == '_' || character == '$' || character == '-';
        let hump = character.is_uppercase() && !current.is_empty();
        if breaks || hump {
            if !current.is_empty() {
                parts.push(std::mem::take(&mut current));
            }
            if breaks {
                continue;
            }
        }
        current.extend(character.to_lowercase());
    }
    if !current.is_empty() {
        parts.push(current);
    }
    parts
}

/// Whether a name begins with a root and carries on in a framework's own
/// casing: `assert`, `assert_eq`, `assertEqual` all begin with `assert`, and
/// `assertion` does not begin with anything.
#[must_use]
pub fn begins_with_root(name: &str, root: &str) -> bool {
    let Some(rest) = name.strip_prefix(root) else {
        return false;
    };
    rest.is_empty()
        || rest.starts_with('_')
        || rest.starts_with(char::is_uppercase)
        || rest.starts_with(char::is_numeric)
}

/// Whether one of a name's words is a root, allowing the plural a package name
/// is often written in: `errors` answers for `error`.
#[must_use]
pub fn holds_word(identifier: &str, roots: &[&str]) -> bool {
    parts(identifier)
        .iter()
        .any(|part| roots.iter().any(|root| same_word(part, root)))
}
