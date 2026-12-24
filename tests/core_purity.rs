//! The dependency directions the tree is built on, held on every source file:
//! core computes and touches nothing outside its arguments, the seams know
//! nothing of the faces that call them, and no rule leans on another.
//!
//! The lines are read as text with every comment taken out, so a doc comment may
//! name what the code beside it must not reach for.

use std::fs;
use std::path::{Path, PathBuf};

/// The parts of the standard library that reach outside a function's arguments.
const REACHES_OUT: [&str; 7] = ["env", "fs", "io", "net", "os", "process", "thread"];

/// What else core may not say: a clock, a stream a person reads, and a layer
/// further out than itself.
const NOT_IN_CORE: [&str; 10] = [
    "SystemTime",
    "Instant::now",
    "println!",
    "eprintln!",
    "print!(",
    "dbg!",
    "git2::",
    "tilth_core::",
    "crate::seams",
    "crate::faces",
];

#[test]
fn core_reaches_for_nothing_outside_its_arguments() {
    for (path, code) in sources("src/core") {
        for needle in NOT_IN_CORE {
            assert!(
                !code.contains(needle),
                "{} says `{needle}`, which core may not",
                path.display()
            );
        }
        for module in std_modules(&code) {
            assert!(
                !REACHES_OUT.contains(&module.as_str()),
                "{} reaches for `std::{module}`, which core may not",
                path.display()
            );
        }
    }
}

#[test]
fn the_seams_know_nothing_of_the_faces() {
    for (path, code) in sources("src/seams") {
        assert!(
            !code.contains("crate::faces"),
            "{} imports a face, and the faces are what call it",
            path.display()
        );
    }
}

/// What two rules share lives beside the rules, in `core`. A rule that reached
/// into another for it would change with that rule, for a reason of its own.
#[test]
fn no_rule_imports_another() {
    let mut read = 0;
    for (path, code) in sources("src/core/rules") {
        let own: Vec<String> = path
            .with_extension("")
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect();
        for face in ["check::", "scan::", "bite::", "super::"] {
            for (at, matched) in code.match_indices(face) {
                let named: String = code[at + matched.len()..]
                    .chars()
                    .take_while(char::is_ascii_alphanumeric)
                    .collect();
                if !is_rule(&named) {
                    continue;
                }
                read += 1;
                assert!(
                    own.contains(&named) || is_table(&path),
                    "{} reaches into the rule `{named}`; what two rules share lives in core",
                    path.display()
                );
            }
        }
    }
    assert!(read > 0, "no rule was named anywhere, so nothing was held");
}

/// Whether a module is named the way a rule's is: a letter and its number.
fn is_rule(name: &str) -> bool {
    name.strip_prefix(|c: char| c.is_ascii_lowercase())
        .is_some_and(|number| !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()))
}

/// The table of a face's detectors, which is the one file that names them all.
fn is_table(path: &Path) -> bool {
    ["check/mod.rs", "scan/mod.rs", "bite/mod.rs"]
        .iter()
        .any(|table| path.ends_with(Path::new("src/core/rules").join(table)))
}

/// The reader below is what the first test stands on, so it is held to the ways
/// the standard library can be named.
#[test]
fn a_grouped_import_names_each_module_in_it() {
    assert_eq!(std_modules("use std::fs::File;"), ["fs"]);
    assert_eq!(
        std_modules("use std::{collections::{BTreeMap, BTreeSet}, fs, io::Read};"),
        ["collections", "fs", "io"]
    );
    assert_eq!(std_modules("let home = std::env::var(\"HOME\");"), ["env"]);
}

/// Every module of the standard library the code names, in the order written.
fn std_modules(code: &str) -> Vec<String> {
    let word = |text: &str| -> String {
        text.trim_start()
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect()
    };
    let mut named = Vec::new();
    for (at, matched) in code.match_indices("std::") {
        let rest = &code[at + matched.len()..];
        let Some(group) = rest.strip_prefix('{') else {
            named.push(word(rest));
            continue;
        };
        named.push(word(group));
        let mut depth = 0;
        for (at, c) in group.char_indices() {
            match c {
                '{' => depth += 1,
                '}' if depth == 0 => break,
                '}' => depth -= 1,
                ',' if depth == 0 => named.push(word(&group[at + 1..])),
                _ => {}
            }
        }
    }
    named.retain(|module| !module.is_empty());
    named
}

/// Every Rust file under a folder, with its comment lines taken out.
fn sources(folder: &str) -> Vec<(PathBuf, String)> {
    let mut stack = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join(folder)];
    let mut found = Vec::new();
    while let Some(path) = stack.pop() {
        if path.is_dir() {
            for entry in fs::read_dir(&path).expect("a source folder should be readable") {
                stack.push(entry.expect("a source entry should be readable").path());
            }
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            let source = fs::read_to_string(&path).expect("a source file should be readable");
            let code = source
                .lines()
                .filter(|line| !line.trim_start().starts_with("//"))
                .collect::<Vec<_>>()
                .join("\n");
            found.push((path, code));
        }
    }
    assert!(!found.is_empty(), "{folder} holds no Rust to read");
    found
}
