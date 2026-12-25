//! The files a repository runs as programs, by its own word.
//!
//! A program prints to whoever ran it, and a library prints to somebody who
//! never asked. Which of the two a file is, a folder's name cannot say. The
//! repository can, in two places: a manifest that runs the file by name, and a
//! first line that names the interpreter the file is handed to.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::core::shell;

/// The manifest that runs files by name.
const MANIFEST: &str = "package.json";

/// What opens a file the operating system hands to an interpreter.
const INTERPRETER: &str = "#!";

/// Whether a path is a manifest that can name the files it runs.
#[must_use]
pub fn is_manifest(path: &str) -> bool {
    path.rsplit('/').next() == Some(MANIFEST)
}

/// Whether a file's first line hands it to an interpreter. `#![…]` is the
/// attribute a Rust file opens with, and the same rule rustc tells them apart by.
#[must_use]
pub fn names_an_interpreter(text: &str) -> bool {
    text.strip_prefix(INTERPRETER)
        .is_some_and(|named| !named.trim_start().starts_with('['))
}

/// The files a manifest runs, as paths from the root of the repository: the
/// ones its `bin` installs, and the one each command of its `scripts` is
/// handed. A manifest that is not JSON runs nothing weeder can name.
#[must_use]
pub fn run_by(manifest: &str, text: &str) -> BTreeSet<String> {
    let Ok(stated) = serde_json::from_str::<Value>(text) else {
        return BTreeSet::new();
    };
    let folder = manifest.rsplit_once('/').map_or("", |(folder, _)| folder);
    let mut named: Vec<String> = match &stated["bin"] {
        Value::String(file) => vec![file.clone()],
        Value::Object(files) => files.values().filter_map(text_of).collect(),
        _ => Vec::new(),
    };
    if let Value::Object(scripts) = &stated["scripts"] {
        named.extend(
            scripts
                .values()
                .filter_map(text_of)
                .flat_map(|line| shell::commands(&line))
                .filter_map(|command| handed(&command)),
        );
    }
    named
        .iter()
        .filter_map(|file| from_root(folder, file))
        .collect()
}

fn text_of(value: &Value) -> Option<String> {
    value.as_str().map(str::to_string)
}

/// The file a command is handed: the first of its words, the program's own name
/// included, that is written as a file with an extension. A flag, a variable set
/// for the command and a pattern are none of them a file.
fn handed(command: &[String]) -> Option<String> {
    command
        .iter()
        .find(|word| {
            let name = word.rsplit('/').next().unwrap_or(word);
            !word.starts_with('-')
                && !word.contains(['=', '*', '{', '$'])
                && name
                    .rsplit_once('.')
                    .is_some_and(|(stem, extension)| !stem.is_empty() && !extension.is_empty())
        })
        .cloned()
}

/// A path written in a file of this folder, read from the root of the
/// repository, or nothing where it climbs out of it.
#[must_use]
pub fn from_root(folder: &str, written: &str) -> Option<String> {
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    for part in written.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    Some(parts.join("/"))
}
