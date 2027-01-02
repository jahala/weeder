//! R7, a module nothing that runs reaches.
//!
//! R2 asks whether a symbol is referenced, and a reference from a test counts.
//! So a refactor can leave half a tree behind with every suite green: the old
//! modules import one another, their tests import them, and no program does.
//! This rule walks from where the repository is entered and names every
//! production module the walk never arrives at.
//!
//! Where a file is entered from is [`entrances`], and what a file names is
//! [`links`]. Both lean the same way: a name that could be either of two files
//! reaches both, because a module called dead that is alive costs a reader more
//! than one that is dead and unnamed.
//!
//! A tree also holds files nobody was meant to import: samples, benchmarks, a
//! script somebody runs by hand. Two things tell a module left behind from
//! those, and a finding needs both. The file only declares, so running it would
//! do nothing and nobody enters by it. And at least half of the modules around
//! it are reached, so it is the exception where it sits: around it means its
//! own folder, or the nearest one above that holds a living module, short of
//! the repository's root, which says nothing about any folder in it.

mod entrances;
mod links;

use std::collections::BTreeSet;

use crate::core::classify::{FileKind, Lang};
use crate::core::config::Config;
use crate::core::finding::{Detection, Message, Stamp};
use crate::core::syntax;
use crate::core::tree::{Tree, TreeFile};

use links::Modules;

pub fn evaluate(tree: &Tree, config: &Config) -> Vec<Detection> {
    let modules = Modules::of(tree);
    let alive = walk(&modules, entrances::of(tree, &modules, config));
    let judged: Vec<usize> = (0..modules.files.len())
        .filter(|at| modules.files[*at].kind() == FileKind::Prod)
        .collect();
    let left: Vec<usize> = judged
        .iter()
        .copied()
        .filter(|at| !alive.contains(at))
        .filter(|at| only_declares(modules.files[*at]))
        .filter(|at| is_the_exception(*at, &judged, &alive, &modules))
        .collect();
    if left.is_empty() {
        return Vec::new();
    }
    let suites = (0..modules.files.len())
        .filter(|at| modules.files[*at].kind() == FileKind::Test)
        .collect();
    let tested = walk(&modules, suites);
    left.into_iter()
        .map(|at| finding(modules.files[at], tested.contains(&at)))
        .collect()
}

/// Every file the walk arrives at from these ones, they themselves included.
fn walk(modules: &Modules, from: BTreeSet<usize>) -> BTreeSet<usize> {
    let mut open: Vec<usize> = from.iter().copied().collect();
    let mut seen = from;
    while let Some(at) = open.pop() {
        for next in modules.named_by(at) {
            if seen.insert(next) {
                open.push(next);
            }
        }
    }
    seen
}

/// Whether at least half of the modules around a file are reached, counting
/// those written in its own family of languages.
fn is_the_exception(
    at: usize,
    judged: &[usize],
    alive: &BTreeSet<usize>,
    modules: &Modules,
) -> bool {
    let file = modules.files[at];
    let mut folder = links::folder(&file.path);
    loop {
        let around: Vec<&usize> = judged
            .iter()
            .filter(|near| {
                let near = modules.files[**near];
                family(near.lang()) == family(file.lang()) && links::is_under(&near.path, folder)
            })
            .collect();
        let living = around.iter().filter(|near| alive.contains(near)).count();
        if living > 0 {
            return living * 2 >= around.len();
        }
        let above = links::folder(folder);
        // A Go package is a folder, so the folders beside one are its peers.
        if folder.is_empty() || (above.is_empty() && file.lang() != Lang::Go) {
            return false;
        }
        folder = above;
    }
}

/// TypeScript and JavaScript import each other and are one family.
fn family(lang: Lang) -> Lang {
    match lang {
        Lang::JavaScript => Lang::TypeScript,
        other => other,
    }
}

/// What a line at the left margin opens where it only declares, in the two
/// languages whose files run from top to bottom.
const DECLARES_IN_PYTHON: [&str; 9] = [
    "from", "import", "def", "class", "async", "try", "except", "else", "finally",
];
const DECLARES_IN_SCRIPT: [&str; 14] = [
    "import",
    "export",
    "const",
    "let",
    "var",
    "function",
    "async",
    "class",
    "abstract",
    "interface",
    "type",
    "enum",
    "declare",
    "namespace",
];

/// Whether a file does nothing when it is run but make its names. Rust and Go
/// run from a `main`, which is an entrance, so any other file only declares.
fn only_declares(file: &TreeFile) -> bool {
    let words: &[&str] = match file.lang() {
        Lang::Python => &DECLARES_IN_PYTHON,
        Lang::TypeScript | Lang::JavaScript => &DECLARES_IN_SCRIPT,
        _ => return true,
    };
    let mask = file.mask();
    (1..=mask.line_count()).all(|line| {
        let code = mask.code(line);
        // Only a line at the margin opens a statement of the file's own, and one
        // that opens with punctuation closes or goes on with what came before.
        if !code.starts_with(syntax::is_identifier) {
            return true;
        }
        let Some(first) = syntax::words(&code).next() else {
            return true;
        };
        words.contains(&first.text) || binds(&code)
    })
}

/// Whether a line gives a name a value: `LIMIT = 3`, `limit: int = 3`. What
/// stands before the `=` is a name, so a call that takes `key=value` is none.
fn binds(code: &str) -> bool {
    code.split_once('=').is_some_and(|(name, value)| {
        !value.starts_with('=') && !name.ends_with(['!', '<', '>']) && !name.contains('(')
    })
}

fn finding(file: &TreeFile, tested: bool) -> Detection {
    let (what, why) = match tested {
        true => (
            "only its own tests reach this module.",
            "a suite keeps it green while no program uses it, so the tests hold behaviour nobody gets.",
        ),
        false => (
            "nothing that runs reaches this module.",
            "a reader has to understand it before finding out that no program does, and a change that needs it finds it out of date.",
        ),
    };
    Detection {
        stamp: Stamp::Rule,
        path: file.path.clone(),
        region: None,
        message: Message {
            what: what.to_string(),
            why: why.to_string(),
            next: "import it where it is needed, delete it, or name it under `[entrypoints] loaded` where something outside the repository loads it.".to_string(),
        },
        fix: None,
        tally: None,
    }
}
