//! What a document cites, before anything is asked of the tree.
//!
//! This reads markdown and nothing else: a line's spans, its links and its prose,
//! and which of those are written in a shape only a path, a command or a symbol is
//! written in.

use crate::core::backticks::{closing, run_length};

/// What a document cited, and what kind of thing it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Citation {
    pub(super) kind: Kind,
    pub(super) text: String,
    /// 1-based, the line of the document the citation is written on.
    pub(super) line: u32,
    /// Which run of the document it sits in, counted from the headings above
    /// it. Two citations under the same heading are about the same thing; two
    /// either side of one need not be.
    pub(super) section: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Path,
    /// The destination of a markdown link, which is a path relative to the
    /// document that writes it.
    Link,
    Command,
    Symbol,
}

/// A citation taken apart into the place it names and the lines it names inside
/// it: the anchor a markdown link ends with comes off, and the `:line` or
/// `:start-end` is handed back rather than dropped, because where the path
/// resolves the line is the other half of what the document claimed.
pub(super) fn split_place(cited: &str) -> (&str, Option<(u32, u32)>) {
    let without_anchor = cited.split('#').next().unwrap_or(cited);
    match without_anchor.rsplit_once(':') {
        Some((path, tail))
            if !tail.is_empty()
                && tail
                    .chars()
                    .all(|character| character.is_ascii_digit() || character == '-') =>
        {
            (path, span_of(tail))
        }
        _ => (without_anchor, None),
    }
}

/// The first and last line a citation's tail names, or `None` where the tail is
/// digits and dashes without being a line or a range: `1-2-3` is a name and
/// `-4` is not a place in a file.
fn span_of(tail: &str) -> Option<(u32, u32)> {
    match tail.split_once('-') {
        Some((start, end)) => Some((start.parse().ok()?, end.parse().ok()?)),
        None => {
            let only = tail.parse().ok()?;
            Some((only, only))
        }
    }
}

/// Every citation a document makes, in the order it makes them.
///
/// Fenced blocks are samples rather than sentences, they hold shell sessions,
/// output and code from other repositories, so what is read here is the inline
/// code spans and the paths written in the prose around them.
///
/// The order is the document's own, spans and prose interleaved as they are
/// written, because a name is answered by the path standing nearest to it and
/// nearest is a question about where the words sit on the page.
pub(super) fn citations(document: &str) -> Vec<Citation> {
    let mut found = Vec::new();
    let mut fence: Option<String> = None;
    let mut section = 0;
    for (index, line) in document.lines().enumerate() {
        let number = index as u32 + 1;
        let trimmed = line.trim_start();
        if let Some(open) = &fence {
            if trimmed.starts_with(open.as_str()) {
                fence = None;
            }
            continue;
        }
        if let Some(open) = fence_opener(trimmed) {
            fence = Some(open);
            continue;
        }
        if is_heading(trimmed) {
            section += 1;
        }
        let pieces = match definition(line) {
            Some(destination) => vec![Piece::Link(destination)],
            None => split_line(line),
        };
        for piece in pieces {
            let cited = match piece {
                Piece::Span(span) => span_citations(&span),
                Piece::Prose(prose) => prose_paths(&prose)
                    .into_iter()
                    .map(|token| (Kind::Path, token))
                    .collect(),
                Piece::Link(destination) => local_destination(&destination)
                    .map(|path| (Kind::Link, path))
                    .into_iter()
                    .collect(),
            };
            for (kind, text) in cited {
                found.push(Citation {
                    kind,
                    text,
                    line: number,
                    section,
                });
            }
        }
    }
    found
}

/// Whether a line opens a section. A heading ends whatever the paragraphs above
/// it were about, so it is where a name stops being answerable to the path the
/// last paragraph named.
fn is_heading(line: &str) -> bool {
    let hashes = line
        .chars()
        .take_while(|character| *character == '#')
        .count();
    (1..=6).contains(&hashes)
        && line[hashes..]
            .chars()
            .next()
            .is_none_or(char::is_whitespace)
}

/// The run of backticks or tildes a fenced block opens with, or `None` where
/// the line opens none.
fn fence_opener(line: &str) -> Option<String> {
    for character in ['`', '~'] {
        let run: String = line
            .chars()
            .take_while(|found| *found == character)
            .collect();
        if run.len() >= 3 {
            return Some(run);
        }
    }
    None
}

/// One run of a line: what a code span holds, the prose between two of them,
/// or where a link written in that prose points.
enum Piece {
    Span(String),
    Prose(String),
    Link(String),
}

/// A line split into the runs it is written from, in the order it writes them.
/// A span opens on a run of backticks and closes on a run of the same length;
/// an unclosed run is not a span, and what follows it is still prose. A link's
/// text stays prose, and its destination is a run of its own, so the two are
/// never read as one token.
fn split_line(line: &str) -> Vec<Piece> {
    let characters: Vec<char> = line.chars().collect();
    let mut pieces = Vec::new();
    let mut prose = String::new();
    let mut index = 0;
    while index < characters.len() {
        let opens_destination = characters[index] == ']'
            && characters.get(index + 1) == Some(&'(')
            && characters[..index].contains(&'[');
        if opens_destination {
            if let Some((destination, end)) = inline_destination(&characters, index + 2) {
                prose.push(']');
                pieces.push(Piece::Prose(std::mem::take(&mut prose)));
                pieces.push(Piece::Link(destination));
                index = end;
                continue;
            }
        }
        if characters[index] != '`' {
            prose.push(characters[index]);
            index += 1;
            continue;
        }
        let opener = run_length(&characters, index);
        match closing(&characters, index + opener, opener) {
            Some(close) => {
                if !prose.is_empty() {
                    pieces.push(Piece::Prose(std::mem::take(&mut prose)));
                }
                pieces.push(Piece::Span(
                    characters[index + opener..close].iter().collect::<String>(),
                ));
                index = close + opener;
            }
            None => {
                prose.extend(&characters[index..index + opener]);
                index += opener;
            }
        }
    }
    if !prose.is_empty() {
        pieces.push(Piece::Prose(prose));
    }
    pieces
}

/// The destination of an inline link, read from just inside its `(`, and where
/// the link ends. A destination is written bare, with its own parentheses
/// balanced, or between angle brackets, and a title in quotes or parentheses
/// may follow it before the `)` that closes the link. `None` where what follows
/// is not a link after all.
fn inline_destination(characters: &[char], from: usize) -> Option<(String, usize)> {
    let blank = |at: usize| characters.get(at).is_some_and(|c| c.is_whitespace());
    let mut index = from;
    while blank(index) {
        index += 1;
    }
    let mut destination = String::new();
    if characters.get(index) == Some(&'<') {
        index += 1;
        while let Some(character) = characters.get(index) {
            index += 1;
            if *character == '>' {
                break;
            }
            destination.push(*character);
        }
    } else {
        let mut depth = 0_usize;
        while let Some(character) = characters.get(index) {
            match character {
                ')' if depth == 0 => break,
                ')' => depth -= 1,
                '(' => depth += 1,
                character if character.is_whitespace() => break,
                _ => {}
            }
            destination.push(*character);
            index += 1;
        }
    }
    while blank(index) {
        index += 1;
    }
    let close = match characters.get(index) {
        Some('"') => Some('"'),
        Some('\'') => Some('\''),
        Some('(') => Some(')'),
        _ => None,
    };
    if let Some(close) = close {
        index += 1;
        while characters.get(index).is_some_and(|c| *c != close) {
            index += 1;
        }
        index += 1;
        while blank(index) {
            index += 1;
        }
    }
    (characters.get(index) == Some(&')')).then_some((destination, index + 1))
}

/// The destination a reference definition gives its label: `[label]: dest`,
/// indented at most three spaces, with an optional title after it. A footnote
/// is written the same way with a caret, and points at text rather than at a
/// place.
fn definition(line: &str) -> Option<String> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent > 3 {
        return None;
    }
    let rest = line[indent..].strip_prefix('[')?;
    let (label, rest) = rest.split_once("]:")?;
    if label.trim().is_empty() || label.starts_with('^') || label.contains('[') {
        return None;
    }
    let rest = rest.trim_start();
    let destination = match rest.strip_prefix('<') {
        Some(inside) => inside.split_once('>')?.0,
        None => rest.split_whitespace().next()?,
    };
    Some(destination.to_string())
}

/// The path a link's destination names in this repository, with its fragment
/// and query taken off, or `None` where it names no such place: a URL, a mail
/// address, an anchor in the same document, a path from the root of a site.
fn local_destination(destination: &str) -> Option<String> {
    let destination = destination.trim();
    let scheme = destination.split_once(':').is_some_and(|(scheme, _)| {
        scheme
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
    });
    if scheme
        || destination.starts_with(['#', '/', '~'])
        || destination.contains(['<', '>', '{', '}'])
    {
        return None;
    }
    let path = destination.split(['#', '?']).next().unwrap_or(destination);
    (!path.is_empty()).then(|| decoded(path))
}

/// A path with the `%` escapes a link writes a space or a bracket in turned
/// back into the characters they stand for. An escape that is not two hex
/// digits is left as it is written.
fn decoded(path: &str) -> String {
    let bytes = path.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let escape = (bytes[index] == b'%')
            .then(|| bytes.get(index + 1..index + 3))
            .flatten()
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match escape {
            Some(byte) => {
                out.push(byte);
                index += 3;
            }
            None => {
                out.push(bytes[index]);
                index += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| path.to_string())
}

/// What a code span cites, and under which authority. A span cites nothing weeder
/// can resolve more often than it cites something, and an empty answer is the
/// common one.
fn span_citations(span: &str) -> Vec<(Kind, String)> {
    let span = span.trim();
    if span.is_empty() {
        return Vec::new();
    }
    if span.split_whitespace().count() > 1 {
        return vec![(Kind::Command, span.to_string())];
    }
    if span.starts_with('-') {
        return Vec::new();
    }
    // A place inside a file: the path, then the name of the thing in it. Both
    // halves have an authority, and both are worth asking.
    if let Some((path, symbol)) = span.split_once("::") {
        if path.contains('/') && looks_like_path(path) {
            let mut found = vec![(Kind::Path, path.to_string())];
            if looks_like_symbol(symbol) {
                found.push((Kind::Symbol, symbol.to_string()));
            }
            return found;
        }
    }
    if looks_like_path(span) {
        return vec![(Kind::Path, span.to_string())];
    }
    if looks_like_symbol(span) {
        return vec![(Kind::Symbol, span.to_string())];
    }
    Vec::new()
}

/// Whether a single-word span names a place: it carries a separator, or it
/// carries a dot with something after it that could be an extension. Whether
/// that extension is one this repository uses is decided when it is resolved.
fn looks_like_path(span: &str) -> bool {
    // A placeholder is a shape rather than a place, an elision is a path
    // somebody chose not to write out, and a URL, a home directory and an
    // absolute path all name something outside this repository.
    if span.contains('<')
        || span.contains('>')
        || span.starts_with("...")
        || span.contains("://")
        || span.contains('@')
        || span.starts_with('/')
        || span.starts_with('~')
    {
        return false;
    }
    if span.contains('/') {
        return true;
    }
    span.rsplit_once('.').is_some_and(|(stem, extension)| {
        !stem.is_empty()
            && !extension.is_empty()
            && extension
                .chars()
                .all(|character| character.is_ascii_alphanumeric())
    })
}

/// Whether a single-word span names a symbol.
///
/// Every language weeder reads spells an identifier the same way, and prose does
/// too: `check`, `warn` and `off` are words in a sentence as often as they are
/// names in a program. What prose does not write is an underscore inside a
/// word, a capital in the middle of one, or a pair of parentheses on the end,
/// so a span carrying one of those is a symbol and a span carrying none of them
/// is left alone.
fn looks_like_symbol(span: &str) -> bool {
    let called = span.ends_with("()");
    let body = span.trim_end_matches("()");
    let segments: Vec<&str> = body.split("::").flat_map(|part| part.split('.')).collect();
    if segments.is_empty() || segments.iter().any(|segment| !is_identifier(segment)) {
        return false;
    }
    let Some(last) = segments.last() else {
        return false;
    };
    called
        || last.contains('_')
        || (last.chars().any(char::is_uppercase) && last.chars().any(char::is_lowercase))
}

fn is_identifier(segment: &str) -> bool {
    let mut characters = segment.chars();
    characters
        .next()
        .is_some_and(|first| first.is_alphabetic() || first == '_')
        && characters.all(|character| character.is_alphanumeric() || character == '_')
}

/// The paths written in prose rather than in a span. A token has to carry a
/// separator and end in an extension to be one: `and/or` and `fire/silent` are
/// English, and `docs/sarif.md` is a place.
fn prose_paths(prose: &str) -> Vec<String> {
    prose
        .split_whitespace()
        .map(trim_punctuation)
        .filter(|token| {
            token.contains('/')
                && looks_like_path(token)
                && token.rsplit_once('.').is_some_and(|(_, extension)| {
                    !extension.is_empty()
                        && extension.len() <= 8
                        && extension
                            .chars()
                            .all(|character| character.is_ascii_alphanumeric())
                })
        })
        .map(ToString::to_string)
        .collect()
}

/// A token with the punctuation a sentence wrapped it in taken back off.
fn trim_punctuation(token: &str) -> &str {
    token
        .trim_start_matches(['(', '[', '{', '"', '\'', '<'])
        .trim_end_matches([')', ']', '}', '"', '\'', '>', ',', ';', ':', '.', '!', '?'])
}
