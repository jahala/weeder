//! What a settings file states, read in the shape it is written in.
//!
//! A manifest, a tool's own settings, a workflow: each is a list of keys, the
//! names each key sits under, and what it is given. This reads that list and says
//! nothing about what any of it means. What a runner collects is
//! [`collection`](crate::core::collection)'s question, and whether a gate was
//! loosened is C4's; both read the same [`Stated`], so they can never disagree
//! about what the file says.
//!
//! A value built by code, rather than written down, is marked [`Stated::built`]
//! and never guessed at.

mod ini;
pub(crate) mod tokens;
mod yaml;

use crate::core::classify::{FileKind, Lang};
use crate::core::settings::ini::stated_as_ini;
use crate::core::settings::tokens::stated_as_tokens;
use crate::core::settings::yaml::stated_as_yaml;
use crate::core::syntax::Mask;

/// One file the collector reads: what it is called, what the classifier made of
/// it, and the one scan of its text the face already did.
#[derive(Debug, Clone, Copy)]
pub struct File<'a> {
    pub path: &'a str,
    pub kind: FileKind,
    pub lang: Lang,
    pub mask: &'a Mask,
}

/// The shapes a settings file is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Syntax {
    /// `key = value` under bracketed headers, values written as data.
    Table,
    /// `key = value` under bracketed headers, values written as they stand and
    /// carried on over indented lines.
    Ini,
    /// Keys nested inside braces.
    Braces,
    /// Statements at the top of a file of code.
    Flat,
    /// Keys nested by how far each line is indented, lists written one item
    /// to a line behind a dash, and a value that runs on over the lines
    /// indented under a key that opens it with `|` or `>`.
    Yaml,
}

/// A file whose whole purpose is to be read by a tool: the ecosystem spells one
/// `<something>.config.<extension>` or opens its name with a dot and closes the
/// stem with `rc`. A file named for what it holds rather than for who reads it
/// is not one.
pub(crate) fn is_dedicated(file: &File<'_>, name: &str) -> bool {
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    (stem.ends_with(".config") || (name.starts_with('.') && stem.ends_with("rc")))
        && (matches!(file.lang, Lang::TypeScript | Lang::JavaScript) || name.ends_with(".json"))
}

/// One setting a file states: the key, the names it is written under, the line
/// it is written on, and what it says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stated {
    pub key: String,
    pub scope: Vec<String>,
    pub line: u32,
    pub entries: Vec<Entry>,
    /// A value written as code rather than as data: weeder can see that the
    /// list is built and not what it will hold.
    pub built: bool,
    pub truth: Option<bool>,
    /// A number written as the value, as the file spells it. A list of paths
    /// holds none, so the rules that read what a run collects never look here;
    /// a threshold is one.
    pub number: Option<String>,
    /// Whether the innermost name it sits under is a repeated table, which
    /// declares a target rather than choosing between them.
    pub declares: bool,
}

/// One value a setting holds, and the line it is written on. A list spread over
/// several lines names each of its entries somewhere, and that is where a
/// reader is sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub text: String,
    pub line: u32,
}

pub(super) fn opened(key: String, scope: &[String], line: u32, declares: bool) -> Stated {
    Stated {
        key,
        scope: scope.to_vec(),
        line,
        declares,
        ..Stated::default()
    }
}

pub(crate) fn truth(word: &str) -> Option<bool> {
    match word {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

pub(super) fn is_number(word: &str) -> bool {
    !word.is_empty()
        && word
            .chars()
            .all(|character| character.is_ascii_digit() || character == '.')
}

/// Every setting a file states, read in the shape its name says it is written
/// in: JSON and a tool's dedicated settings script in braces, TOML in tables,
/// INI and `setup.cfg` in sections, YAML by indentation. This is for a rule
/// that judges what a setting says, a threshold, a switch, a list of codes,
/// rather than what a runner collects, and it reads every file of those shapes
/// rather than the ones a runner's settings live in. A file whose name says
/// nothing about how it is written states nothing here.
#[must_use]
pub fn stated(file: &File<'_>) -> Vec<Stated> {
    if file.kind == FileKind::Generated {
        return Vec::new();
    }
    match written_as(file) {
        // JSON with comments is what a compiler's own settings file is
        // usually written in, and a `//` there ends the line.
        Some(Syntax::Braces) => stated_as_tokens(file, Syntax::Braces, true),
        Some(syntax) => stated_as(file, syntax),
        None => Vec::new(),
    }
}

/// Every setting a file states, read in the syntax the caller knows it by.
#[must_use]
pub fn stated_as(file: &File<'_>, syntax: Syntax) -> Vec<Stated> {
    match syntax {
        Syntax::Yaml => stated_as_yaml(file),
        Syntax::Ini => stated_as_ini(file),
        _ => stated_as_tokens(file, syntax, false),
    }
}

/// The shape a file is written in, by its name.
fn written_as(file: &File<'_>) -> Option<Syntax> {
    let name = file.path.rsplit('/').next().unwrap_or(file.path);
    let extension = name
        .rsplit_once('.')
        .filter(|(stem, _)| !stem.is_empty())
        .map(|(_, extension)| extension);
    match extension {
        Some("yml" | "yaml") => Some(Syntax::Yaml),
        Some("toml") => Some(Syntax::Table),
        Some("ini" | "cfg") => Some(Syntax::Ini),
        Some("json" | "jsonc") => Some(Syntax::Braces),
        _ if is_dedicated(file, name) => Some(Syntax::Braces),
        // A dotfile named for the tool that reads it is written in sections,
        // unless it opens with a brace.
        None if name.starts_with('.') && name.ends_with("rc") => {
            let opens = (1..=file.mask.line_count())
                .map(|line| file.mask.outside_comments(line).trim().to_string())
                .find(|text| !text.is_empty());
            if opens.is_some_and(|text| text.starts_with('{')) {
                Some(Syntax::Braces)
            } else {
                Some(Syntax::Ini)
            }
        }
        _ => None,
    }
}
