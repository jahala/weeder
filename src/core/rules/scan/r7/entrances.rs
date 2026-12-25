//! Where a repository is entered: the files something outside its own imports
//! opens.
//!
//! Some say so themselves, by their name, by an interpreter on their first
//! line, or by a `main`. A file that is no code says so for others: a manifest,
//! a workflow, a shell script or a page names the file it runs. Prose names
//! files too, and running none of them is what makes it prose.

use std::collections::BTreeSet;

use crate::core::classify::{FileKind, Lang};
use crate::core::config::Config;
use crate::core::glob;
use crate::core::program;
use crate::core::rules::export;
use crate::core::tree::{Tree, TreeFile};

use super::links::{self, Modules};

/// The files a tool opens by name, beside the ones whose exports are an entry
/// point.
const OPENED_BY_NAME: [&str; 3] = ["__main__.py", "setup.py", "build.rs"];

/// The name a compiled program is entered through.
const MAIN: &str = "main";

/// What a Python file asks to learn whether it is the program.
const IS_THE_PROGRAM: &str = "if __name__";

/// What a file that is written to be read ends in, and a listing of versions,
/// which names packages and never a file.
const PROSE: [&str; 8] = ["md", "mdx", "rst", "txt", "csv", "svg", "lock", "jsonl"];

/// What a page loads a file with. The rest of a page is prose.
const LOADS: [&str; 2] = ["src=", "href="];

pub fn of(tree: &Tree, modules: &Modules, config: &Config) -> BTreeSet<usize> {
    let mut found: BTreeSet<usize> = (0..modules.files.len())
        .filter(|at| {
            let file = modules.files[*at];
            file.kind() != FileKind::Test && opens_itself(file, config)
        })
        .collect();
    for file in &tree.files {
        if modules.at(&file.path).is_none() && !is_prose(file) {
            found.extend(named_in(file, modules));
        }
    }
    found.extend(modules.public_packages());
    found.retain(|at| modules.files[*at].kind() != FileKind::Test);
    found
}

fn opens_itself(file: &TreeFile, config: &Config) -> bool {
    let name = file.name();
    // A settings file written as code, whichever tool opens it.
    file.kind() == FileKind::Config
        || name.starts_with('.')
        || name.contains(".config")
        || OPENED_BY_NAME.contains(&name)
        || export::is_entry_file(name)
        || program::names_an_interpreter(file.text())
        || glob::matches_any(&config.cli_entrypoints, &file.path)
        || glob::matches_any(&config.loaded_entrypoints, &file.path)
        || match file.lang() {
            Lang::Rust | Lang::Go => file
                .outline
                .definitions
                .iter()
                .any(|definition| definition.name == MAIN),
            Lang::Python => (1..=file.mask().line_count())
                .any(|line| file.mask().code(line).starts_with(IS_THE_PROGRAM)),
            _ => false,
        }
}

fn is_prose(file: &TreeFile) -> bool {
    file.extension()
        .is_some_and(|extension| PROSE.contains(&extension.as_str()))
}

/// The files a manifest, a workflow, a script or a page names.
fn named_in(file: &TreeFile, modules: &Modules) -> BTreeSet<usize> {
    let folder = links::folder(&file.path);
    let page = file
        .extension()
        .is_some_and(|extension| extension == "html" || extension == "htm");
    let mut found = BTreeSet::new();
    for line in file.text().lines() {
        if page {
            for loads in LOADS {
                for loaded in line.split(loads).skip(1) {
                    let written = loaded.trim_start_matches(['"', '\'']);
                    let end = written.find(['"', '\'', ' ', '>']).unwrap_or(written.len());
                    found.extend(modules.spelled(folder, &written[..end]));
                }
            }
            continue;
        }
        for word in line.split(|character: char| !links::spells_a_path(character)) {
            let word = word.trim_end_matches('.');
            if word.contains('.') {
                found.extend(modules.spelled(folder, word));
                // `app.cli:run` names the function to call in a module.
                found.extend(modules.dotted(word));
            }
        }
    }
    found
}
