//! The shapes a repository declares for itself, under `[[shapes]]`.
//!
//! The catalogue holds what is dishonest in any repository. What is wrong only
//! in this one, a print in library code, a clock read outside the clock module,
//! is the repository's to state, and a line of prose nobody enforces rots. A
//! shape states it as words that may not be written, in the part of a line it
//! names, in the files it names, and weeder reports it under the id, the level
//! and the sentence the repository gave it.
//!
//! The words are matched as written and never as a pattern: a shape is an
//! invariant somebody can read, and a search language would be another tool's
//! job done worse. They are matched whole, so `print(` leaves `pprint(` alone.
//!
//! Only a line the change adds is judged, as with every rule of `check`, so a
//! repository can declare a shape it already breaks and stop it spreading.

use serde::Deserialize;

use crate::core::catalogue;
use crate::core::change::{Change, Side};
use crate::core::classify::FileKind;
use crate::core::config::ConfigError;
use crate::core::finding::{Finding, Level, Message, Region};
use crate::core::pattern;
use crate::core::syntax::{is_identifier, Mask};

/// One `[[shapes]]` table, read and found sound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shape {
    /// The id it reports under and an allowance names, `L1`.
    pub id: String,
    /// What was found, as one line, the way a catalogue rule says it.
    pub name: String,
    pub level: Level,
    /// Why it matters here, in the repository's own words.
    pub message: String,
    /// The words that may not be written.
    pub needle: String,
    /// The part of a line they are looked for in.
    pub place: Place,
    /// The kind of file it applies to, or every kind.
    pub kind: Option<FileKind>,
    /// The path patterns it applies under, or every path where there is none.
    pub paths: Vec<String>,
}

/// The part of a line a shape reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Code,
    Comment,
    Literal,
    Any,
}

const PLACES: [(&str, Place); 4] = [
    ("code", Place::Code),
    ("comment", Place::Comment),
    ("literal", Place::Literal),
    ("any", Place::Any),
];

const KINDS: [(&str, FileKind); 8] = [
    ("prod", FileKind::Prod),
    ("test", FileKind::Test),
    ("config", FileKind::Config),
    ("manifest", FileKind::Manifest),
    ("generated", FileKind::Generated),
    ("guardrail", FileKind::Guardrail),
    ("workflow", FileKind::Workflow),
    ("other", FileKind::Other),
];

const LEVELS: [(&str, Level); 2] = [("block", Level::Block), ("warn", Level::Warn)];

/// A finding for each line the change added that a shape refuses.
#[must_use]
pub fn judge(changes: &[Change], shapes: &[Shape]) -> Vec<Finding> {
    let mut found = Vec::new();
    for change in changes {
        let Some(path) = change.diff.new_path.as_deref() else {
            continue;
        };
        for shape in shapes.iter().filter(|shape| shape.applies_under(path)) {
            found.extend(
                change
                    .added()
                    .filter(|(line, text)| shape.refuses(&change.after, *line, text))
                    .map(|(line, _)| shape.finding(path, line)),
            );
        }
    }
    found
}

impl Shape {
    /// What the shape reads to decide and who stands behind it, so a consumer
    /// of a log never takes it for one of weeder's own.
    #[must_use]
    pub fn described(&self) -> String {
        format!(
            "{} This repository declares the rule in its weeder.toml, where it looks for `{}` in the lines a change adds. weeder's calibration has not measured it.",
            self.message.trim(),
            self.needle
        )
    }

    fn applies_under(&self, path: &str) -> bool {
        self.paths.is_empty()
            || self
                .paths
                .iter()
                .any(|pattern| pattern::covers(pattern, path))
    }

    fn refuses(&self, side: &Side, line: u32, text: &str) -> bool {
        // Asked of the bare text first: nearly every line of a change holds no
        // shape's words, and reading its parts costs more than that.
        writes(text, &self.needle)
            && self.applies_to(side, line)
            && self.is_written_in(side.mask(), line, text)
    }

    /// Whether the line is of the kind the shape names. Rust keeps its tests in
    /// the file they test, so there the line decides and not the file.
    fn applies_to(&self, side: &Side, line: u32) -> bool {
        match self.kind {
            None => true,
            Some(FileKind::Test) => side.is_test_line(line),
            Some(FileKind::Prod) => side.is(FileKind::Prod) && !side.is_test_line(line),
            Some(kind) => side.is(kind),
        }
    }

    fn is_written_in(&self, mask: &Mask, line: u32, text: &str) -> bool {
        match self.place {
            Place::Code => writes(&mask.code(line), &self.needle),
            Place::Comment => writes(&mask.comments(line), &self.needle),
            Place::Literal => writes(&mask.literals(line), &self.needle),
            Place::Any => writes(text, &self.needle),
        }
    }

    fn finding(&self, path: &str, line: u32) -> Finding {
        Finding {
            rule: self.id.clone(),
            level: self.level,
            path: path.to_string(),
            region: Some(Region {
                start_line: line,
                end_line: line,
            }),
            message: Message {
                what: format!(
                    "this line writes `{}`, which this repository's weeder.toml declares as {}: {}",
                    self.needle, self.id, self.name
                ),
                why: self.message.clone(),
                next: format!(
                    "write it another way, or say why it stands here in a `Weeder-allow: {}` trailer.",
                    self.id
                ),
            },
            fix: None,
            suppressed: None,
            tally: None,
            together: Vec::new(),
        }
    }
}

/// Whether a line writes these words, whole: where the first or the last of
/// them is part of a name, the name ends there.
fn writes(line: &str, needle: &str) -> bool {
    let opens = needle.chars().next().is_some_and(is_identifier);
    let closes = needle.chars().next_back().is_some_and(is_identifier);
    line.match_indices(needle).any(|(at, _)| {
        let before = line[..at].chars().next_back();
        let after = line[at + needle.len()..].chars().next();
        !(opens && before.is_some_and(is_identifier))
            && !(closes && after.is_some_and(is_identifier))
    })
}

/// One `[[shapes]]` table as `weeder.toml` writes it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawShape {
    id: String,
    name: String,
    #[serde(rename = "match")]
    needle: String,
    #[serde(rename = "in")]
    place: Option<String>,
    kind: Option<String>,
    paths: Option<Vec<String>>,
    level: String,
    message: String,
}

/// The shapes a repository declared, or the first one weeder cannot hold it to
/// and the key to put right.
pub(crate) fn read(declared: Vec<RawShape>) -> Result<Vec<Shape>, ConfigError> {
    let mut shapes: Vec<Shape> = Vec::new();
    for raw in declared {
        let shape = read_one(raw)?;
        if shapes.iter().any(|held| held.id == shape.id) {
            return Err(refused_id(
                &shape.id,
                "is declared twice, and a finding under it could mean either. give each shape an id of its own",
            ));
        }
        shapes.push(shape);
    }
    Ok(shapes)
}

fn read_one(raw: RawShape) -> Result<Shape, ConfigError> {
    let id = raw.id;
    if !is_an_id(&id) {
        return Err(refused_id(
            &id,
            "is not an id an allowance could name. write capital letters and then a number, such as `L1`",
        ));
    }
    if catalogue::rule(&id).is_some() {
        return Err(refused_id(
            &id,
            "is a rule of weeder's own, and one id cannot mean two things. weeder never uses the letter L, so `L1` is free",
        ));
    }
    let refuse = |key: &str, message: String| ConfigError {
        key: format!("shapes.{id}.{key}"),
        message,
    };
    for (key, text) in [
        ("name", &raw.name),
        ("match", &raw.needle),
        ("message", &raw.message),
    ] {
        if text.trim().is_empty() {
            return Err(refuse(
                key,
                "is empty, and a shape says what it is, what it looks for and why it matters"
                    .to_string(),
            ));
        }
    }
    if raw.needle.contains(['\n', '\r']) {
        return Err(refuse(
            "match",
            "runs over more than one line, and a shape is looked for in one line at a time"
                .to_string(),
        ));
    }
    if raw.paths.as_ref().is_some_and(Vec::is_empty) {
        return Err(refuse(
            "paths",
            "names no path, so the shape would judge nothing. leave the key out to judge every path"
                .to_string(),
        ));
    }
    let paths = raw.paths.unwrap_or_default();
    if let Some(misplaced) = paths.iter().find_map(|path| pattern::misplaced(path)) {
        return Err(refuse("paths", misplaced));
    }
    let word = |key: &str, written: &str, words: &str| {
        refuse(key, format!("`{written}` is not one of {words}"))
    };
    let place = match raw.place {
        None => Place::Code,
        Some(written) => {
            one_of(&PLACES, &written).ok_or_else(|| word("in", &written, &listed(&PLACES)))?
        }
    };
    let kind = match raw.kind {
        None => None,
        Some(written) => {
            Some(one_of(&KINDS, &written).ok_or_else(|| word("kind", &written, &listed(&KINDS)))?)
        }
    };
    let level =
        one_of(&LEVELS, &raw.level).ok_or_else(|| word("level", &raw.level, &listed(&LEVELS)))?;
    Ok(Shape {
        name: raw.name,
        level,
        message: raw.message,
        needle: raw.needle,
        place,
        kind,
        paths,
        id,
    })
}

/// Whether an id is one an allowance beside a line is read for: capital
/// letters, then a number.
fn is_an_id(id: &str) -> bool {
    let number = id.trim_start_matches(|character: char| character.is_ascii_uppercase());
    number.len() < id.len()
        && !number.is_empty()
        && number.chars().all(|character| character.is_ascii_digit())
}

fn refused_id(id: &str, why: &str) -> ConfigError {
    ConfigError {
        key: "shapes.id".to_string(),
        message: format!("`{id}` {why}"),
    }
}

fn one_of<T: Copy>(words: &[(&str, T)], written: &str) -> Option<T> {
    words
        .iter()
        .find(|(word, _)| *word == written)
        .map(|(_, meant)| *meant)
}

fn listed<T>(words: &[(&str, T)]) -> String {
    let words: Vec<String> = words.iter().map(|(word, _)| format!("`{word}`")).collect();
    words.join(", ")
}
