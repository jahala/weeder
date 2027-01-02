//! A gate's own setting, moved the loose way.

use crate::core::change::{Change, Side};
use crate::core::finding::{Detection, Level, Message, Region, Stamp};
use crate::core::settings::{self, Entry, Stated};
use std::collections::BTreeSet;

/// The words a key, the table it sits in or the file it is written in is
/// spelled with when the setting belongs to a gate rather than to anything
/// else the file configures.
const GATES: &[&str] = &["lint", "check", "rule", "warn", "error"];

/// The words a key is spelled with when it lists what a gate looks away from.
const LOOKING_AWAY: &[&str] = &["ignore", "disable", "exclude"];

/// The levels a lint refuses or reports at, and the ones it is silent at.
const REPORTING: &[&str] = &["forbid", "deny", "warn", "warning", "error"];

const SILENT: &[&str] = &["allow", "off"];

/// The words a switch is spelled with when turning it on makes a checker
/// refuse more.
const STRICT: &[&str] = &["strict", "disallow"];

/// The settings a change moved the way that lets a gate refuse less.
pub(super) fn settings_loosened(path: &str, change: &Change) -> Vec<Detection> {
    let Some(old_path) = change.diff.old_path.as_deref() else {
        return Vec::new();
    };
    let read = |path: &str, side: &Side| -> Vec<Stated> {
        if side.content.is_none() {
            return Vec::new();
        }
        settings::stated(&settings::File {
            path,
            kind: side.kind(),
            lang: side.lang(),
            mask: side.mask(),
        })
    };
    let before = read(old_path, &change.before);
    if before.is_empty() {
        return Vec::new();
    }
    let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
    let mut findings = Vec::new();
    for setting in read(path, &change.after) {
        let was = before
            .iter()
            .find(|was| was.key == setting.key && was.scope == setting.scope);
        if let Some(how) = loosened(&name, was, &setting) {
            findings.push(Detection {
                stamp: Stamp::Override(Level::Warn),
                path: path.to_string(),
                region: Some(Region {
                    start_line: setting.line,
                    end_line: setting.line,
                }),
                message: how,
                fix: None,
                tally: None,
            });
        }
    }
    findings
}

/// A setting's name and every name it sits under, run together in lower case
/// and without the dashes and underscores the formats spell words apart with.
pub(super) fn spelled(setting: &Stated) -> String {
    setting
        .scope
        .iter()
        .chain(std::iter::once(&setting.key))
        .map(|name| name.to_ascii_lowercase().replace(['-', '_'], ""))
        .collect::<Vec<_>>()
        .join(".")
}

/// The setting as a reader finds it in the file: the names it sits under and
/// its own, joined with dots, a list item left out.
fn dotted(setting: &Stated) -> String {
    setting
        .scope
        .iter()
        .chain(std::iter::once(&setting.key))
        .filter(|name| !name.is_empty() && !name.starts_with('['))
        .cloned()
        .collect::<Vec<_>>()
        .join(".")
}

fn loosened(file: &str, was: Option<&Stated>, now: &Stated) -> Option<Message> {
    let words = spelled(now);
    let key = now.key.to_ascii_lowercase().replace(['-', '_'], "");
    let gate = GATES
        .iter()
        .any(|word| words.contains(word) || file.contains(word));
    let shown = dotted(now);
    let next = "restore the setting, or write why the gate may refuse less in a `Weeder-allow: C4` trailer.".to_string();

    if LOOKING_AWAY.iter().any(|word| key.contains(word)) && gate {
        // A key the base did not write held no codes.
        let held: BTreeSet<String> = was.map(|was| codes(&was.entries)).unwrap_or_default();
        let added: Vec<String> = codes(&now.entries)
            .into_iter()
            .filter(|code| !held.contains(code))
            .collect();
        if added.is_empty() {
            return None;
        }
        let listed: Vec<String> = added.iter().map(|code| format!("`{code}`")).collect();
        return Some(Message {
            what: format!("{} added to `{shown}`.", phrase(&listed)),
            why: "the linter still runs and no longer reports what those codes name, so the code they catch lands unread.".to_string(),
            next: "take the codes back out, or write why the linter may look away from them in a `Weeder-allow: C4` trailer.".to_string(),
        });
    }
    let was = was?;
    if let (Some((before, from)), Some((after, to))) = (number(was), number(now)) {
        if after < before && is_threshold(file, &words) {
            return Some(Message {
                what: format!("`{shown}` was lowered from {from} to {to}."),
                why: "the coverage gate still runs and now passes code it used to refuse."
                    .to_string(),
                next,
            });
        }
        return None;
    }
    if was.truth == Some(true)
        && now.truth == Some(false)
        && STRICT.iter().any(|word| key.contains(word))
    {
        return Some(Message {
            what: format!("`{shown}` was turned off."),
            why: "the checker still runs and now lets through what the switch made it refuse."
                .to_string(),
            next,
        });
    }
    let (before, after) = (first_text(was)?, first_text(now)?);
    if before == "strict" && after != "strict" {
        return Some(Message {
            what: format!("`{shown}` was moved from `strict` to `{after}`."),
            why: "the checker still runs and now lets through what the strict mode made it refuse."
                .to_string(),
            next,
        });
    }
    if gate && REPORTING.contains(&before.as_str()) && SILENT.contains(&after.as_str()) {
        return Some(Message {
            what: format!("`{shown}` was lowered from `{before}` to `{after}`."),
            why: "the lint still runs and no longer reports what it was set to refuse.".to_string(),
            next,
        });
    }
    None
}

/// The codes a list of entries names, an entry written as a line of them read
/// as each code it holds.
fn codes(entries: &[Entry]) -> BTreeSet<String> {
    entries
        .iter()
        .flat_map(|entry| {
            entry
                .text
                .split([',', ' ', '\t'])
                .map(str::trim)
                .filter(|code| !code.is_empty())
                .map(ToString::to_string)
                .collect::<Vec<_>>()
        })
        .collect()
}

fn phrase(listed: &[String]) -> String {
    match listed {
        [one] => format!("{one} was"),
        [rest @ .., last] => format!("{} and {last} were", rest.join(", ")),
        [] => String::new(),
    }
}

/// A number a setting states, as a value and as the file spells it.
pub(super) fn number(setting: &Stated) -> Option<(f64, &str)> {
    let spelled = setting.number.as_deref()?;
    // A value that does not read as a number is no threshold to compare.
    spelled.parse().ok().map(|value| (value, spelled))
}

fn first_text(setting: &Stated) -> Option<String> {
    setting
        .entries
        .first()
        .map(|entry| entry.text.trim().to_ascii_lowercase())
}

/// Whether a number is a coverage threshold: the setting or its file says
/// coverage and the setting says threshold or minimum, or the key says the
/// run fails under it.
fn is_threshold(file: &str, words: &str) -> bool {
    let covered = words.contains("cover") || file.contains("cover");
    let bound = words.contains("threshold") || words.contains("minimum") || words.contains(".min");
    words.contains("failunder") || (covered && bound)
}
