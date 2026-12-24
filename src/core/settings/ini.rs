//! Settings written as sections of raw values, with no quotes to take off.

use crate::core::settings::{opened, truth, Entry, File, Stated};

/// Every setting a file of sections and raw values states. A value here is text
/// as it stands, with no quotes to take off, and it carries on over the lines
/// indented under it.
pub(crate) fn stated_as_ini(file: &File<'_>) -> Vec<Stated> {
    let mut found: Vec<Stated> = Vec::new();
    let mut scope: Vec<String> = Vec::new();
    let mut open: Option<usize> = None;
    for line in 1..=file.mask.line_count() {
        let raw = file.mask.outside_comments(line);
        let stripped = raw.split(['#', ';']).next().unwrap_or_default();
        let text = stripped.trim();
        if text.is_empty() {
            open = None;
            continue;
        }
        if stripped.starts_with(char::is_whitespace) {
            if let Some(index) = open {
                found[index].entries.push(Entry {
                    text: text.to_string(),
                    line,
                });
            }
            continue;
        }
        open = None;
        if let Some(header) = text
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'))
        {
            scope = vec![header.to_string()];
            continue;
        }
        let Some((key, value)) = text.split_once('=') else {
            continue;
        };
        let mut stated = opened(key.trim().to_string(), &scope, line, false);
        let value = value.trim();
        stated.truth = truth(value);
        if !value.is_empty() && stated.truth.is_none() {
            stated.entries.push(Entry {
                text: value.to_string(),
                line,
            });
        }
        found.push(stated);
        open = Some(found.len() - 1);
    }
    found
}
