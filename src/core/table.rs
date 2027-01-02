//! The findings of a run as a person reads them in a terminal.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use crate::core::finding::{Finding, Level};
use crate::core::prose::counted;
use crate::core::sarif::{parts, rank, region, sarif_level, SarifLevel};
use crate::core::suppress::{Suppression, SuppressionSource, MARKER, TRAILER};

/// One row per finding for a terminal: level, rule, `path:line`, the what, and
/// under it, indented beneath the rule, why it matters and what to do next,
/// each wrapped to a readable width. A finding that tells an act done in many
/// places names the first on its row and the others last. An allowance this run did not honour is
/// read back under those, so nobody wonders whether weeder saw it. Block
/// findings first, then warnings, then notes; inside a level by path then line.
/// The last line counts each level.
pub fn render(findings: &[Finding]) -> String {
    written(findings, "")
}

/// The same table for a scan, whose rows run to hundreds on a real repository:
/// above the counts, one line for each rule that reported more than once, with
/// the files that hold the most of it.
pub fn render_scan(findings: &[Finding]) -> String {
    written(findings, &spread(findings))
}

/// How many files a rule's line names before it counts the rest together.
const FILES_NAMED: usize = 3;

/// Where each rule's findings are, the rule with the most of them first.
fn spread(findings: &[Finding]) -> String {
    let mut rules: BTreeMap<&str, BTreeMap<&str, usize>> = BTreeMap::new();
    for finding in findings {
        *rules
            .entry(&finding.rule)
            .or_default()
            .entry(&finding.path)
            .or_default() += 1;
    }
    let mut rules: Vec<(&str, usize, BTreeMap<&str, usize>)> = rules
        .into_iter()
        .map(|(rule, files)| (rule, files.values().sum(), files))
        .filter(|(_, total, _)| *total > 1)
        .collect();
    rules.sort_by_key(|(_, total, _)| Reverse(*total));

    let mut lines = String::new();
    for (rule, total, files) in rules {
        let in_files = counted(files.len(), "file");
        let mut files: Vec<(&str, usize)> = files.into_iter().collect();
        files.sort_by_key(|(_, held)| Reverse(*held));
        let mut named: Vec<String> = files
            .iter()
            .take(FILES_NAMED)
            .map(|(path, held)| format!("{held} in {path}"))
            .collect();
        let elsewhere: usize = files.iter().skip(FILES_NAMED).map(|(_, held)| held).sum();
        if elsewhere > 0 {
            named.push(format!("{elsewhere} elsewhere"));
        }
        lines.push_str(&format!(
            "  {rule}  {total} in {in_files}: {}\n",
            named.join(", ")
        ));
    }
    lines
}

fn written(findings: &[Finding], closing: &str) -> String {
    let mut rows: Vec<Row> = findings.iter().map(row).collect();
    rows.sort_by(|left, right| {
        rank(left.level)
            .cmp(&rank(right.level))
            .then_with(|| left.path.cmp(&right.path))
            .then_with(|| left.line.cmp(&right.line))
    });

    let level_width = rows.iter().map(|row| row.level.word().len()).max();
    let rule_width = rows.iter().map(|row| row.rule.len()).max();
    let place_width = rows.iter().map(|row| row.place.len()).max();

    let indent = " ".repeat(level_width.unwrap_or_default() + 2);
    let mut table = String::new();
    for (index, row) in rows.iter().enumerate() {
        let line = format!(
            "{level:<level_width$}  {rule:<rule_width$}  {place:<place_width$}  {what}",
            level = row.level.word(),
            rule = row.rule,
            place = row.place,
            what = row.what,
            level_width = level_width.unwrap_or_default(),
            rule_width = rule_width.unwrap_or_default(),
            place_width = place_width.unwrap_or_default(),
        );
        table.push_str(line.trim_end());
        table.push('\n');
        // A finding that says what an earlier row already said, the same rule
        // with the same why and next, names that row instead of saying it again:
        // one conflict block is three markers and one fact. The log keeps every
        // result whole, because a consumer reads a result on its own.
        let first = rows[..index]
            .iter()
            .find(|earlier| says_the_same(earlier, row));
        let mut said: Vec<(&str, &str)> = match first {
            Some(first) => {
                table.push_str(&format!(
                    "{indent}{:<LABEL_WIDTH$}{} for why and next\n",
                    "see", first.place
                ));
                Vec::new()
            }
            None => vec![("why", &row.why), ("next", &row.next)],
        };
        if first.is_none_or(|first| first.said != row.said) {
            said.push(("said", &row.said));
        }
        for (label, text) in said {
            for (index, part) in wrapped(text).into_iter().enumerate() {
                let label = if index == 0 { label } else { "" };
                table.push_str(&format!("{indent}{label:<LABEL_WIDTH$}{part}\n"));
            }
        }
        for (index, place) in row.also.iter().enumerate() {
            let label = if index == 0 { "also" } else { "" };
            table.push_str(&format!("{indent}{label:<LABEL_WIDTH$}{place}\n"));
        }
    }

    table.push_str(closing);
    let count = |level: SarifLevel| rows.iter().filter(|row| row.level == level).count();
    table.push_str(&format!(
        "{}, {}, {}\n",
        counted(count(SarifLevel::Error), "error"),
        counted(count(SarifLevel::Warning), "warning"),
        counted(count(SarifLevel::Note), "note"),
    ));
    table
}

/// How wide the label in front of a why or a next is, with the space after it.
const LABEL_WIDTH: usize = "next  ".len();

/// How many characters of a why or a next one line of the table carries. A
/// sentence longer than that wraps onto the lines below, indented to where its
/// text starts, so a terminal of any width reads it as a paragraph rather than
/// as one line running off the edge.
const WRAP: usize = 72;

/// A sentence broken between words into lines of at most [`WRAP`] characters.
/// A word longer than that stands on a line of its own rather than being cut.
/// A sentence with nothing in it gives no lines at all.
fn wrapped(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        let needed = current.chars().count() + 1 + word.chars().count();
        if !current.is_empty() && needed > WRAP {
            lines.push(std::mem::take(&mut current));
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

struct Row {
    level: SarifLevel,
    rule: String,
    path: String,
    line: u32,
    place: String,
    /// The other places of the act this row tells, one to a line.
    also: Vec<String>,
    what: String,
    why: String,
    next: String,
    /// The allowance written for this finding and not honoured, and what would
    /// make it count. Empty where there is none.
    said: String,
}

/// Where a finding is, as `path:line`, or the path alone for a whole file.
fn place(finding: &Finding) -> String {
    match region(finding) {
        Some(region) => format!("{}:{}", finding.path, region.start_line),
        None => finding.path.clone(),
    }
}

fn row(finding: &Finding) -> Row {
    let [what, why, next] = parts(finding);
    let line = region(finding).map(|region| region.start_line).unwrap_or(0);
    let mut places: Vec<String> = finding.told().iter().map(place).collect();
    places.dedup();
    let place = places.remove(0);
    Row {
        level: sarif_level(finding.level),
        rule: finding.rule.clone(),
        path: finding.path.clone(),
        line,
        place,
        also: places,
        what: what.to_string(),
        why: why.to_string(),
        next: next.to_string(),
        said: finding
            .suppressed
            .as_ref()
            .and_then(|suppression| refused(finding.level, suppression))
            .unwrap_or_default(),
    }
}

/// What an allowance this run did not honour said, and what would make it
/// count. An honoured one left the finding a note, and there is nothing to say.
fn refused(level: Level, suppression: &Suppression) -> Option<String> {
    let reason = &suppression.reason;
    match (level, &suppression.source) {
        (Level::Note, _) => None,
        (Level::Block, SuppressionSource::CommitTrailer) => Some(format!(
            "\"{reason}\", in a {TRAILER} trailer. under --strict it counts once a person with write access approves the pull request at its newest commit."
        )),
        // A warning stops nothing, so its trailer waits on no one.
        (Level::Warn, SuppressionSource::CommitTrailer) => {
            Some(format!("\"{reason}\", in a {TRAILER} trailer."))
        }
        (_, SuppressionSource::InlineComment) => Some(format!(
            "\"{reason}\", in a {MARKER} marker on the line. a marker is the change's own word, so under --strict it never counts."
        )),
    }
}

/// Whether two rows say one thing: the same rule, the same why, the same next.
/// The what is each finding's own and is never folded.
fn says_the_same(left: &Row, right: &Row) -> bool {
    left.rule == right.rule && left.why == right.why && left.next == right.next
}
