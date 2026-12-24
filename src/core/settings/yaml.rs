//! Settings written in YAML, where a key sits under another by its indentation.

use crate::core::settings::{is_number, opened, truth, Entry, File, Stated};

/// One name a line of YAML sits under: the column it was written at, what it
/// is called, and whether it is an item of a list, which is named for its
/// place in the list, or a key, which counts the items written under it.
#[derive(Debug)]
struct Level {
    column: usize,
    name: String,
    item: bool,
    items: usize,
    /// The setting the key opened, which a list of plain values written under
    /// it adds its entries to.
    stated: Option<usize>,
}

/// Every setting a YAML file states. Each key is stated under the keys and the
/// list items above it, an item named for its place in its list, `[0]` first,
/// so the second step of a job reads as `jobs`, the job, `steps`, `[1]`. A
/// plain value is an entry, a list of plain values is an entry for each, and a
/// value opened with `|` or `>` is an entry for each line indented under it.
/// Anchors, flow mappings and values carried over lines without a marker are
/// read as the text they are, which is what a key in a workflow is written as.
pub(super) fn stated_as_yaml(file: &File<'_>) -> Vec<Stated> {
    let mut document = Document::default();
    for line in 1..=file.mask.line_count() {
        document.read(line, &file.mask.outside_comments(line));
    }
    document.found
}

/// A YAML file as far as it has been read.
#[derive(Default)]
struct Document {
    found: Vec<Stated>,
    /// The keys and list items the next line may be written under.
    levels: Vec<Level>,
    /// A value opened with `|` or `>`: the column the key was written at, and
    /// the setting its lines are entries of.
    block: Option<(usize, usize)>,
}

impl Document {
    fn read(&mut self, line: u32, raw: &str) {
        let column = raw.len() - raw.trim_start().len();
        if self.continues_a_block(line, raw, column) {
            return;
        }
        let rest = uncommented(raw.trim_start()).trim_end();
        if rest.is_empty() || rest.starts_with("---") || rest == "..." {
            return;
        }
        self.leave_levels(rest, column);
        let (rest, column) = self.enter_items(line, rest, column);
        if let Some((key, value)) = key_of(rest) {
            self.state(line, column, key, value.trim());
        }
    }

    /// Whether the line belongs to a value opened with `|` or `>` above it, and
    /// was kept as one. The first line written back out closes the value.
    fn continues_a_block(&mut self, line: u32, raw: &str, column: usize) -> bool {
        let Some((opened, index)) = self.block else {
            return false;
        };
        if raw.trim().is_empty() {
            return true;
        }
        if column > opened {
            self.found[index].entries.push(Entry {
                text: raw.trim().to_string(),
                line,
            });
            return true;
        }
        self.block = None;
        false
    }

    /// Leaves every level this line is not written under.
    fn leave_levels(&mut self, rest: &str, column: usize) {
        while let Some(top) = self.levels.last() {
            let kept = top.column < column || (top.column == column && is_item(rest) && !top.item);
            if kept {
                break;
            }
            self.levels.pop();
        }
    }

    /// Enters each list item the line opens, and answers what is written after
    /// them and the column it starts at: nothing where the item is a plain
    /// value, which is then an entry of the key above it.
    fn enter_items<'a>(
        &mut self,
        line: u32,
        mut rest: &'a str,
        mut column: usize,
    ) -> (&'a str, usize) {
        while is_item(rest) {
            let after = &rest[1..];
            let gap = after.len() - after.trim_start().len();
            let place = self.levels.last_mut().map_or(0, |parent| {
                parent.items += 1;
                parent.items - 1
            });
            self.levels.push(Level {
                column,
                name: format!("[{place}]"),
                item: true,
                items: 0,
                stated: None,
            });
            column += 1 + gap;
            rest = after.trim_start();
            if rest.is_empty() || is_item(rest) || key_of(rest).is_some() {
                continue;
            }
            // A plain value in a list is a value of the key above it, not a
            // place anything else is written under.
            let item_column = self.levels.pop().map_or(column, |item| item.column);
            if let Some(index) = self.levels.last().and_then(|parent| parent.stated) {
                if rest.starts_with(['|', '>']) {
                    self.block = Some((item_column, index));
                } else {
                    self.found[index].entries.push(Entry {
                        text: scalar(rest).to_string(),
                        line,
                    });
                }
            }
            rest = "";
        }
        (rest, column)
    }

    /// Keeps the setting a key states, and the level or block it opens.
    fn state(&mut self, line: u32, column: usize, key: String, value: &str) {
        let scope: Vec<String> = self.levels.iter().map(|level| level.name.clone()).collect();
        let mut stated = opened(key.clone(), &scope, line, false);
        let index = self.found.len();
        if value.is_empty() {
            self.levels.push(Level {
                column,
                name: key,
                item: false,
                items: 0,
                stated: Some(index),
            });
        } else if value.starts_with(['|', '>']) {
            self.block = Some((column, index));
        } else {
            read_value(&mut stated, value, line);
        }
        self.found.push(stated);
    }
}

/// Reads a value written on its key's own line: a flow list is an entry for
/// each part, and a plain value is a truth, a number or an entry.
fn read_value(stated: &mut Stated, value: &str, line: u32) {
    if let Some(listed) = value
        .strip_prefix('[')
        .and_then(|inner| inner.strip_suffix(']'))
    {
        stated.entries.extend(
            listed
                .split(',')
                .map(|part| scalar(part.trim()))
                .filter(|part| !part.is_empty())
                .map(|part| Entry {
                    text: part.to_string(),
                    line,
                }),
        );
        return;
    }
    let text = scalar(value);
    let plain = text.len() == value.len();
    if plain {
        stated.truth = truth(&text.to_ascii_lowercase());
        if stated.truth.is_some() {
            return;
        }
        if is_number(text) {
            stated.number = Some(text.to_string());
            return;
        }
    }
    stated.entries.push(Entry {
        text: text.to_string(),
        line,
    });
}

/// Whether a line of YAML opens an item of a list.
fn is_item(text: &str) -> bool {
    text == "-" || text.starts_with("- ")
}

/// A line of YAML up to the comment it carries: a `#` at the start or after a
/// space, outside a quoted string.
fn uncommented(text: &str) -> &str {
    let mut quote: Option<char> = None;
    let mut previous = ' ';
    for (at, character) in text.char_indices() {
        match quote {
            Some(open) if character == open => quote = None,
            Some(_) => {}
            None if matches!(character, '"' | '\'') && previous.is_whitespace() => {
                quote = Some(character);
            }
            None if character == '#' && previous.is_whitespace() => return &text[..at],
            None => {}
        }
        previous = character;
    }
    text
}

/// The key a line of YAML states and the value written after it, or nothing
/// where the line is a plain value. A key is one word, or a quoted string, with
/// a colon behind it and a space or the end of the line behind that.
fn key_of(text: &str) -> Option<(String, &str)> {
    if let Some(quote) = text
        .chars()
        .next()
        .filter(|first| matches!(first, '"' | '\''))
    {
        let close = text[1..].find(quote)? + 1;
        let after = text[close + 1..].strip_prefix(':')?;
        if !(after.is_empty() || after.starts_with(char::is_whitespace)) {
            return None;
        }
        return Some((text[1..close].to_string(), after));
    }
    let bytes = text.as_bytes();
    let at = (0..bytes.len()).find(|&at| {
        bytes[at] == b':'
            && bytes
                .get(at + 1)
                .is_none_or(|next| next.is_ascii_whitespace())
    })?;
    let key = &text[..at];
    if key.is_empty()
        || key.contains(|character: char| {
            character.is_whitespace() || "\"'{}[],&*!|>%@`".contains(character)
        })
    {
        return None;
    }
    Some((key.to_string(), &text[at + 1..]))
}

/// A plain value as it reads, without the quotes a quoted one is written in.
fn scalar(text: &str) -> &str {
    let text = text.trim();
    for quote in ['"', '\''] {
        if let Some(inner) = text
            .strip_prefix(quote)
            .and_then(|rest| rest.strip_suffix(quote))
        {
            return inner;
        }
    }
    text
}
