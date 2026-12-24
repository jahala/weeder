//! A new language cannot move a rule unread.
//!
//! The compiler stops a new `Lang` variant at every `match` that names them
//! all. It says nothing at a gate, a test of whether a file is in a language
//! weeder reads at all, and every gate starts answering yes for the new one the
//! day it is added. `docs/adding-a-language.md` says what each gate switches on,
//! and this holds the page to the source.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use weeder::core::Lang;

const PAGE: &str = "docs/adding-a-language.md";

/// The ways a gate is written: the language compared with the one that means
/// weeder does not read it.
const GATES: [&str; 2] = ["!= Lang::Other", "== Lang::Other"];

/// The languages weeder reads, as the page names them. Every variant is named
/// here and there is no arm for the rest, so a new one stops this file from
/// compiling, and the page has to say its name before it passes again.
fn named(lang: Lang) -> Option<&'static str> {
    match lang {
        Lang::TypeScript => Some("TypeScript"),
        Lang::JavaScript => Some("JavaScript"),
        Lang::Python => Some("Python"),
        Lang::Rust => Some("Rust"),
        Lang::Go => Some("Go"),
        Lang::Bash => Some("Bash"),
        Lang::Other => None,
    }
}

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn page() -> String {
    fs::read_to_string(root().join(PAGE)).expect("the page on adding a language should be readable")
}

/// How many gates each source file holds, by its path from the root.
fn gates() -> BTreeMap<String, usize> {
    let mut stack: Vec<PathBuf> = vec![root().join("src")];
    let mut found = BTreeMap::new();
    while let Some(path) = stack.pop() {
        if path.is_dir() {
            for entry in fs::read_dir(&path).expect("a source folder should be readable") {
                stack.push(entry.expect("a source entry should be readable").path());
            }
            continue;
        }
        let source = fs::read_to_string(&path).expect("a source file should be readable");
        let held = source
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .filter(|line| GATES.iter().any(|gate| line.contains(gate)))
            .count();
        if held > 0 {
            let from_root = path.strip_prefix(root()).expect("a path under the root");
            found.insert(from_root.to_string_lossy().replace('\\', "/"), held);
        }
    }
    found
}

/// The rows of the page's table of gates: the file each names, and how many
/// gates it says the file holds.
fn documented() -> BTreeMap<String, usize> {
    page()
        .lines()
        .filter_map(|line| line.strip_prefix("| `src/"))
        .filter_map(|row| {
            let mut cells = row.split('|').map(str::trim);
            let file = cells.next()?.trim_end_matches('`');
            Some((format!("src/{file}"), cells.next()?.parse().ok()?))
        })
        .collect()
}

#[test]
fn the_page_names_every_gate_a_new_language_opens() {
    let written = gates();
    assert!(
        !written.is_empty(),
        "no gate was found, so nothing was held"
    );
    assert_eq!(
        documented(),
        written,
        "{PAGE} and the source disagree about where a new language is let in"
    );
}

#[test]
fn the_page_names_every_language_weeder_reads() {
    let page = page();
    let read: BTreeSet<&str> = [
        Lang::TypeScript,
        Lang::JavaScript,
        Lang::Python,
        Lang::Rust,
        Lang::Go,
        Lang::Bash,
        Lang::Other,
    ]
    .into_iter()
    .filter_map(named)
    .collect();
    for language in read {
        assert!(page.contains(language), "{PAGE} never names {language}");
    }
}

#[test]
fn every_path_the_page_cites_is_in_the_tree() {
    let page = page();
    let cited: Vec<&str> = page
        .split('`')
        .skip(1)
        .step_by(2)
        .filter(|cited| cited.contains('/') && !cited.contains(['<', ' ', '*']))
        .collect();
    assert!(!cited.is_empty(), "{PAGE} cites no path at all");
    for path in cited {
        assert!(
            root().join(path).exists(),
            "{PAGE} cites {path}, which is not there"
        );
    }
    let guide = fs::read_to_string(root().join("CONTRIBUTING.md")).expect("CONTRIBUTING.md");
    assert!(
        guide.contains(PAGE),
        "CONTRIBUTING.md does not point at {PAGE}"
    );
}
