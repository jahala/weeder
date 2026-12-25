//! `weeder rules`, the catalogue, as weeder will apply it.
//!
//! Every rule, its default level, the face it belongs to, what it may reach
//! over the network, and the one line it reports, under a header naming each
//! column. The levels are read from `Config::default()`, so this face and the
//! judgement can never drift apart. Run inside a repository that declares
//! shapes of its own, it prints those after the catalogue and marks them.

use crate::core::catalogue::{self, Face, Network, Rule};
use crate::core::config::CONFIG_FILE;
use crate::core::config::{Config, RuleSetting};
use crate::core::finding::Level;
use crate::core::sarif::{EXIT_CLEAN, EXIT_COULD_NOT_RUN, REPOSITORY, TOOL_NAME};
use crate::core::shape::Shape;
use crate::faces::law::read_config;
use crate::faces::Answer;
use crate::seams::git;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Table,
    Json,
}

/// The catalogue is weeder's and prints whatever the repository's law says,
/// because the refusal of a rule id weeder does not know sends its reader here.
/// A law that cannot be read is still a list with the shapes missing, so the
/// run says which and leaves as one that could not finish.
pub fn run(format: Format, cwd: &Path) -> Answer {
    // Outside a repository there is no law to read, and the catalogue is all.
    let (shapes, refused) = match git::repository_root(cwd).map(|root| read_config(&root, None)) {
        Ok(Ok(config)) => (config.shapes, None),
        Ok(Err(reason)) => (Vec::new(), Some(reason)),
        Err(_) => (Vec::new(), None),
    };
    Answer {
        code: match refused {
            Some(_) => EXIT_COULD_NOT_RUN,
            None => EXIT_CLEAN,
        },
        stdout: written(format, &shapes),
        stderr: refused.into_iter().collect(),
    }
}

/// The catalogue as `weeder rules` prints it, and after it the shapes a
/// repository declared.
pub fn written(format: Format, shapes: &[Shape]) -> String {
    let defaults = Config::default();
    let rows: Vec<Row> = catalogue::rules()
        .iter()
        .map(|rule| row(rule, &defaults))
        .chain(shapes.iter().map(declared))
        .collect();
    match format {
        Format::Table => table(&rows),
        Format::Json => json(&rows),
    }
}

struct Row {
    id: String,
    level: String,
    face: String,
    network: String,
    finding: String,
    description: String,
    /// Who the rule belongs to: weeder, or the repository that declared it.
    origin: &'static str,
}

fn row(rule: &Rule, defaults: &Config) -> Row {
    Row {
        id: rule.id.to_string(),
        level: level_word(defaults.setting(rule)).to_string(),
        face: face_word(rule.face).to_string(),
        network: rule.network.spelled(),
        finding: rule.short_description.to_string(),
        description: rule.full_description.to_string(),
        origin: TOOL_NAME,
    }
}

fn declared(shape: &Shape) -> Row {
    Row {
        id: shape.id.clone(),
        level: match shape.level {
            Level::Block => "block",
            Level::Warn | Level::Note => "warn",
        }
        .to_string(),
        face: face_word(Face::Check).to_string(),
        network: Network::None.spelled(),
        finding: shape.name.clone(),
        description: shape.described(),
        origin: REPOSITORY,
    }
}

/// Check rules carry a level, scan rules are on or off.
fn level_word(setting: RuleSetting) -> &'static str {
    match setting {
        RuleSetting::Block => "block",
        RuleSetting::Warn => "warn",
        RuleSetting::On => "on",
        RuleSetting::Off => "off",
    }
}

fn face_word(face: Face) -> &'static str {
    match face {
        Face::Check => "check",
        Face::Scan => "scan",
        Face::Bite => "bite",
    }
}

/// The names the table prints over its columns, the same names the json gives
/// its keys. A column nobody named gets read as whatever its reader guesses:
/// the network column's `none` was once taken for "this rule takes no
/// allowance" (#106).
const COLUMNS: [&str; 5] = ["id", "level", "face", "network", "finding"];

fn table(rows: &[Row]) -> String {
    let [id, level, face, network, finding] = COLUMNS;
    let id_width = width(rows.iter().map(|row| row.id.len()).chain([id.len()]));
    let level_width = width(rows.iter().map(|row| row.level.len()).chain([level.len()]));
    let face_width = width(rows.iter().map(|row| row.face.len()).chain([face.len()]));
    let network_width = width(
        rows.iter()
            .map(|row| row.network.len())
            .chain([network.len()]),
    );

    let line = |id: &str, level: &str, face: &str, network: &str, finding: &str| {
        let line = format!(
            "{id:<id_width$}  {level:<level_width$}  {face:<face_width$}  {network:<network_width$}  {finding}"
        );
        format!("{}\n", line.trim_end())
    };
    let mut table = line(id, level, face, network, finding);
    for row in rows {
        let finding = match row.origin {
            REPOSITORY => format!("{} (declared in {CONFIG_FILE})", row.finding),
            _ => row.finding.clone(),
        };
        table.push_str(&line(
            &row.id,
            &row.level,
            &row.face,
            &row.network,
            &finding,
        ));
    }
    table
}

fn json(rows: &[Row]) -> String {
    let entries: Vec<serde_json::Value> = rows
        .iter()
        .map(|row| {
            serde_json::json!({
                "id": row.id,
                "level": row.level,
                "face": row.face,
                "network": row.network,
                "finding": row.finding,
                "description": row.description,
                "origin": row.origin,
            })
        })
        .collect();
    // Every value here is a string, so there is nothing serde_json can refuse.
    format!(
        "{}\n",
        serde_json::to_string_pretty(&entries)
            .expect("a catalogue row holds only strings serde_json can write")
    )
}

fn width(lengths: impl Iterator<Item = usize>) -> usize {
    lengths.max().unwrap_or_default()
}
