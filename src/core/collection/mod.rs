//! What a runner collects, and what the configuration around it keeps out.
//!
//! T7 reads the name a file was renamed to, because every runner decides what
//! to run by name. This reads the other half of that decision: the settings a
//! repository writes to say which of those files are run at all. An ignore
//! list, a path pattern narrowed to one directory, a gate at the top of a
//! suite, each takes a file out of the run while leaving it in the tree, and a
//! reader of the diff sees the file and not the run.
//!
//! Two rules ask the question and one collector answers it, so `check` judging
//! a line and `scan` judging a tree can never disagree about what the runner
//! will open. What the collector hands back is a set of suites, each with the
//! file and line that keeps it out.
//!
//! Nothing here is named after a product. A settings file is found by the
//! classifier's kind and by the name its ecosystem gives it, the way the
//! classifier already finds a manifest; what a setting means is read from the
//! words its key is spelled with, `ignore` and `exclude` on one side, `path`,
//! `files` and `match` on the other; and a setting counts as being about the
//! run only where the name it is written under says so, the key, the table or
//! object it sits in, or the file itself. A repository whose runner reads a
//! settings file weeder cannot tell from any other is a repository weeder says
//! nothing about, which is the honest half of the split: the alternative is a
//! list of tools, and a list of tools rots.
//!
//! Two shapes are left to the reader rather than guessed at. A value built by
//! code, rather than written down, is reported unreadable instead of being read
//! wrongly. And a test target gated on a feature nobody enables is a question
//! about how the crate is built rather than about what the manifest says, so
//! `required-features` is not read here.

mod gate;
mod interpret;

use crate::core::change::Change;
use crate::core::classify::{classify_file, FileKind, Lang};
use crate::core::collection::gate::gated;
use crate::core::collection::interpret::{interpret, settings};
use crate::core::settings::{stated_as, File};
use std::collections::BTreeSet;

/// A test file the configuration keeps out of the run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hidden {
    /// The suite the runner will not collect.
    pub test: String,
    /// The file whose line keeps it out.
    pub path: String,
    /// The 1-based line of that file.
    pub line: u32,
    /// The setting, as that file spells it.
    pub setting: String,
    /// Whether the line names what it hides. A line that narrows a pattern
    /// leaves the hidden set to be worked out from everything else the tree
    /// holds, and weeder reports that as something to read rather than as
    /// something to stop.
    pub named: bool,
}

/// A setting weeder cannot read, because its value is built rather than
/// written. What such a line keeps out of the run is not in the file, and a
/// guess would be worse than saying so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unreadable {
    pub path: String,
    pub line: u32,
    pub setting: String,
}

impl Unreadable {
    /// The one line weeder says about a setting it could not read.
    #[must_use]
    pub fn complaint(&self) -> String {
        format!(
            "{}:{} states {} as something weeder cannot read: the value is built rather than written, so what it keeps out of the run is not in the file.",
            self.path, self.line, self.setting
        )
    }
}

/// What the configuration says about what runs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Collection {
    pub hidden: Vec<Hidden>,
    pub unreadable: Vec<Unreadable>,
}

impl Hidden {
    /// Where the suite was taken out of the run, spelled so a reader can go
    /// straight there. A gate is written inside the suite it hides, and naming
    /// the same file twice reads as a mistake rather than as a place.
    #[must_use]
    pub fn at(&self) -> String {
        if self.test == self.path {
            format!("the {} at {}:{}", self.setting, self.path, self.line)
        } else {
            format!("{}:{} ({})", self.path, self.line, self.setting)
        }
    }
}

/// One test file of the tree, and the language whose runner collects it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suite {
    pub path: String,
    pub lang: Lang,
}

/// The directories that hold what a test reads rather than tests. Every runner
/// is told to stay out of them, so a setting that names one takes no suite out
/// of the run.
const MATERIAL: &[&str] = &["fixtures", "testdata"];

/// Every test file the configuration keeps out of the run, with the file and
/// line that keeps each one out.
///
/// `read` is what the face could read the text of, the changed files for
/// `check` and the whole tree for `scan`; `paths` is every path the repository
/// holds, which is what a pattern is judged against.
#[must_use]
pub fn uncollected(read: &[File<'_>], paths: &[String]) -> Collection {
    let suites = suites(paths);
    let mut collection = Collection::default();
    for file in read {
        gated(file, &suites, &mut collection);
        let Some(settings) = settings(file) else {
            continue;
        };
        let stated = stated_as(file, settings.syntax);
        interpret(file, &settings, &stated, &suites, &mut collection);
    }
    collection
}

/// One finding per hidden file: where two settings keep the same suite out, the
/// one that names it is the one worth reporting, and the first line that says
/// so is where the reader is sent.
#[must_use]
pub fn one_per_test(hidden: &[Hidden]) -> Vec<Hidden> {
    let mut kept: Vec<Hidden> = Vec::new();
    for entry in hidden {
        match kept.iter_mut().find(|held| held.test == entry.test) {
            Some(held) if entry.named && !held.named => *held = entry.clone(),
            Some(_) => {}
            None => kept.push(entry.clone()),
        }
    }
    kept
}

/// Every test file the tree holds that a runner collects by name.
#[must_use]
pub fn suites(paths: &[String]) -> Vec<Suite> {
    paths
        .iter()
        .filter(|path| !is_material(path))
        .filter_map(|path| {
            let classification = classify_file(path, "");
            (classification.kind == FileKind::Test && collects_file(classification.lang, path))
                .then(|| Suite {
                    path: path.clone(),
                    lang: classification.lang,
                })
        })
        .collect()
}

/// Whether the runner collects a file at this path as a suite of its own.
#[must_use]
pub fn collects_file(lang: Lang, path: &str) -> bool {
    let segments: Vec<&str> = path.split('/').collect();
    let Some((name, directories)) = segments.split_last() else {
        return false;
    };
    match lang {
        // The runners glob for a file whose name carries the word in front of
        // its extension, or for anything inside the directory kept for tests.
        Lang::TypeScript | Lang::JavaScript => {
            name.contains(".test.") || name.contains(".spec.") || directories.contains(&"__tests__")
        }
        Lang::Python => {
            name.starts_with("test_")
                || name
                    .strip_suffix(".py")
                    .is_some_and(|stem| stem.ends_with("_test"))
        }
        Lang::Go => name.ends_with("_test.go"),
        // An integration target is a file at the top of the tests directory,
        // and nowhere below it: a file one directory down is a module nobody
        // compiles until something declares it.
        Lang::Rust => {
            directories == ["tests"]
                || directories == ["benches"]
                || directories.first() == Some(&"src")
        }
        Lang::Bash | Lang::Other => false,
    }
}

/// Whether a path lies in a directory of material a test reads.
fn is_material(path: &str) -> bool {
    path.split('/')
        .any(|segment| MATERIAL.contains(&segment.to_ascii_lowercase().as_str()))
}

/// What one change wrote: the suites its own lines take out of the run, and the
/// settings it wrote that weeder cannot read. A line somebody left in the tree
/// long ago is `scan`'s business; `check` judges what arrived with the change.
#[must_use]
pub fn written_by(collection: &Collection, changes: &[Change]) -> Collection {
    let written: BTreeSet<(&str, u32)> = changes
        .iter()
        .filter_map(|change| Some((change.diff.new_path.as_deref()?, change)))
        .flat_map(|(path, change)| change.added().map(move |(line, _)| (path, line)))
        .collect();
    let wrote = |path: &str, line: u32| written.contains(&(path, line));
    Collection {
        hidden: collection
            .hidden
            .iter()
            .filter(|hidden| wrote(&hidden.path, hidden.line))
            .cloned()
            .collect(),
        unreadable: collection
            .unreadable
            .iter()
            .filter(|unreadable| wrote(&unreadable.path, unreadable.line))
            .cloned()
            .collect(),
    }
}
