//! What a file names, resolved to the files of the tree.
//!
//! A module is known by its path without its extension, and a package's own
//! file by its folder as well. A name written from where the file stands is
//! followed exactly. One written from somewhere else, a source folder, an
//! alias, a workspace package, is matched by how its end reads, so it reaches
//! every file it could mean.

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};

use crate::core::classify::{FileKind, Lang};
use crate::core::program;
use crate::core::syntax;
use crate::core::tree::{Tree, TreeFile};

/// The files that stand for the folder they are in.
const STANDS_FOR_ITS_FOLDER: [&str; 3] = ["index", "__init__", "mod"];

/// The Rust files whose modules sit beside them, rather than in a folder of
/// their own name. Any other file with a `main` is a crate's root as well.
const ROOTS_OF_A_CRATE: [&str; 3] = ["lib", "main", "mod"];

/// The Go folder only its own module may import from.
const INTERNAL: &str = "internal";

pub struct Modules<'a> {
    /// The code of the tree, in the tree's order.
    pub files: Vec<&'a TreeFile>,
    by_path: BTreeMap<&'a str, usize>,
    /// Each module by its path without an extension.
    by_module: BTreeMap<&'a str, Vec<usize>>,
    /// The module paths that end in a name, and the file names likewise.
    ends_in: BTreeMap<&'a str, BTreeSet<&'a str>>,
    /// The files directly inside a folder.
    inside: BTreeMap<&'a str, Vec<usize>>,
    /// The folders whose last segment is a name.
    folders: BTreeMap<&'a str, BTreeSet<&'a str>>,
    /// The Go modules of the tree: the folder each is in, and its name.
    go: Vec<(&'a str, &'a str)>,
    /// What each file names, read the first time the walk stands on it.
    links: Vec<OnceCell<BTreeSet<usize>>>,
}

impl<'a> Modules<'a> {
    pub fn of(tree: &'a Tree) -> Modules<'a> {
        // A shell script names files and is imported by none, and a TypeScript
        // declaration file is read by the compiler without anybody naming it.
        let files: Vec<&TreeFile> = tree
            .code()
            .filter(|file| file.lang() != Lang::Bash && !file.path.ends_with(".d.ts"))
            .collect();
        let mut modules = Modules {
            by_path: BTreeMap::new(),
            by_module: BTreeMap::new(),
            ends_in: BTreeMap::new(),
            inside: BTreeMap::new(),
            folders: BTreeMap::new(),
            go: tree.files.iter().filter_map(go_module).collect(),
            links: files.iter().map(|_| OnceCell::new()).collect(),
            files,
        };
        for (at, file) in modules.files.iter().enumerate() {
            let within = folder(&file.path);
            modules.by_path.insert(&file.path, at);
            modules.inside.entry(within).or_default().push(at);
            modules
                .folders
                .entry(last(within))
                .or_default()
                .insert(within);
            let module = stem(&file.path);
            let mut known = vec![module];
            if STANDS_FOR_ITS_FOLDER.contains(&last(module)) {
                known.push(within);
            }
            for name in known {
                modules.by_module.entry(name).or_default().push(at);
                modules.ends_in.entry(last(name)).or_default().insert(name);
            }
        }
        modules
    }

    pub fn at(&self, path: &str) -> Option<usize> {
        self.by_path.get(path).copied()
    }

    /// The files this one names.
    pub fn named_by(&self, at: usize) -> impl Iterator<Item = usize> + '_ {
        self.links[at]
            .get_or_init(|| self.read(self.files[at]))
            .iter()
            .copied()
    }

    fn read(&self, file: &TreeFile) -> BTreeSet<usize> {
        let mut found = self.in_literals(file);
        match file.lang() {
            Lang::Python => self.python(file, &mut found),
            Lang::Rust => self.rust(file, &mut found),
            // The files of a package see one another without a word, and a
            // package's tests see it.
            Lang::Go => found.extend(self.package(folder(&file.path)).filter(|near| {
                self.files[*near].kind() != FileKind::Test || file.kind() == FileKind::Test
            })),
            _ => {}
        }
        found
    }

    /// What a file names in quotes: an import where the language quotes one, a
    /// module loaded while running, a worker, a file handed to a child process.
    fn in_literals(&self, file: &TreeFile) -> BTreeSet<usize> {
        let from = folder(&file.path);
        let mut found = BTreeSet::new();
        for line in 1..=file.mask().line_count() {
            for literal in file.mask().literal_runs(line) {
                let written = literal.text.trim_matches(['"', '\'', '`']);
                if written.is_empty() || !written.chars().all(spells_a_path) {
                    continue;
                }
                found.extend(self.spelled(from, written));
                match file.lang() {
                    Lang::Go => found.extend(self.go_package(written)),
                    Lang::TypeScript | Lang::JavaScript => found.extend(self.aliased(written)),
                    _ => {}
                }
                if !written.contains('/') {
                    found.extend(self.dotted(written));
                }
            }
        }
        found
    }

    /// The files a path spells, as written in a file of this folder: with its
    /// extension or without, and from there or from anywhere the path ends the
    /// way it does.
    pub fn spelled(&self, from: &str, written: &str) -> Vec<usize> {
        if written.starts_with('.') {
            let Some(path) = program::from_root(from, written) else {
                return Vec::new();
            };
            // `./draw.js` is how a TypeScript file names `draw.ts`.
            let mut found = self.module(&path);
            found.extend(self.module(stem(&path)));
            found.extend(self.at(&path));
            if found.is_empty() {
                found = self.compiled_from(&path);
            }
            return found;
        }
        let written = written.trim_start_matches('/');
        let module = stem(written);
        if module == written {
            return Vec::new();
        }
        let found: Vec<usize> = self
            .ending_in(module)
            .filter(|at| is_or_ends(&self.files[*at].path, written))
            .collect();
        match found.is_empty() {
            true => self.compiled_from(written),
            false => found,
        }
    }

    /// What a script the tree does not hold was compiled from: `dist/cli.js` is
    /// built from a `cli` module, wherever the sources are kept.
    fn compiled_from(&self, written: &str) -> Vec<usize> {
        let source = stem_of_code(written);
        if source == written {
            return Vec::new();
        }
        let mut rest = source;
        while let Some((_, below)) = rest.split_once('/') {
            let found: Vec<usize> = self
                .ending_in(below)
                .filter(|at| self.files[*at].lang() == Lang::TypeScript)
                .collect();
            if !found.is_empty() {
                return found;
            }
            rest = below;
        }
        Vec::new()
    }

    /// `app.cli:run`, or `app.cli` alone.
    pub fn dotted(&self, written: &str) -> Vec<usize> {
        let module = written.split(':').next().unwrap_or(written);
        if !module.contains('.') || module.starts_with('.') || module.contains('/') {
            return Vec::new();
        }
        self.ending_in(&module.replace('.', "/")).collect()
    }

    /// A bare TypeScript name with a path in it: `@/shared/units` by an alias,
    /// `tools/text` and `@scope/tools/text` by a workspace.
    fn aliased(&self, written: &str) -> Vec<usize> {
        if written.starts_with('.') {
            return Vec::new();
        }
        let whole = stem_of_code(written);
        let mut found = Vec::new();
        let mut rest = Some(whole);
        for _ in 0..3 {
            let Some(name) = rest.filter(|name| !name.is_empty()) else {
                break;
            };
            if name.contains('/') || name != whole {
                found.extend(self.ending_in(name));
            }
            rest = name.split_once('/').map(|(_, rest)| rest);
        }
        found
    }

    fn module(&self, path: &str) -> Vec<usize> {
        self.by_module.get(path).cloned().unwrap_or_default()
    }

    /// The modules whose path is this one or ends in it, on a whole segment.
    fn ending_in<'b>(&'b self, module: &'b str) -> impl Iterator<Item = usize> + 'b {
        self.ends_in
            .get(last(module))
            .into_iter()
            .flatten()
            .filter(move |known| !module.is_empty() && is_or_ends(known, module))
            .flat_map(|known| self.by_module.get(known).into_iter().flatten())
            .copied()
    }

    /// `import a.b`, `from a import b` and `from . import b`, each to the module
    /// it names. A name taken out of a package may be a module of it, so a file
    /// of the package whose name the importer writes is one it names.
    fn python(&self, file: &TreeFile, found: &mut BTreeSet<usize>) {
        let mask = file.mask();
        let mut packages: Vec<String> = Vec::new();
        for line in 1..=mask.line_count() {
            let code = mask.code(line);
            let code = code.trim_start();
            if let Some(rest) = code.strip_prefix("import ") {
                for one in rest.split(',') {
                    let name = one.split_whitespace().next().unwrap_or_default();
                    let mut path = name.replace('.', "/");
                    // `import a.b` runs `a` on the way to `b`.
                    while !path.is_empty() {
                        found.extend(self.ending_in(&path));
                        path = folder(&path).to_string();
                    }
                }
            } else if let Some(rest) = code.strip_prefix("from ") {
                let name = rest.split_whitespace().next().unwrap_or_default();
                let dots = name.chars().take_while(|dot| *dot == '.').count();
                let path = name[dots..].replace('.', "/");
                if dots == 0 {
                    found.extend(self.ending_in(&path));
                    let known = self.folders.get(last(&path)).into_iter().flatten();
                    packages.extend(
                        known
                            .filter(|known| is_or_ends(known, &path))
                            .map(ToString::to_string),
                    );
                } else {
                    let mut base = folder(&file.path);
                    for _ in 1..dots {
                        base = folder(base);
                    }
                    if let Some(path) = program::from_root(base, &path) {
                        found.extend(self.module(&path));
                        packages.push(path);
                    }
                }
            }
        }
        if packages.is_empty() {
            return;
        }
        let written: BTreeSet<String> = (1..=mask.line_count())
            .flat_map(|line| {
                let code = mask.code(line);
                syntax::words(&code)
                    .map(|word| word.text.to_string())
                    .collect::<Vec<String>>()
            })
            .collect();
        for package in packages {
            found.extend(
                self.inside
                    .get(package.as_str())
                    .into_iter()
                    .flatten()
                    .filter(|at| written.contains(last(stem(&self.files[**at].path)))),
            );
        }
    }

    /// `mod name;`, to the file the compiler opens for it. A path given in an
    /// attribute is a literal, and is read as one.
    fn rust(&self, file: &TreeFile, found: &mut BTreeSet<usize>) {
        let module = stem(&file.path);
        let is_root = ROOTS_OF_A_CRATE.contains(&last(module))
            || file.kind() == FileKind::Test
            || file
                .outline
                .definitions
                .iter()
                .any(|definition| definition.name == "main");
        let own = if is_root { folder(module) } else { module };
        for line in 1..=file.mask().line_count() {
            let code = file.mask().code(line);
            let words: Vec<syntax::Word> = syntax::words(&code).collect();
            for pair in words.windows(2) {
                if pair[0].text == "mod" && pair[1].after == Some(';') {
                    if let Some(path) = program::from_root(own, pair[1].text) {
                        found.extend(self.module(&path));
                    }
                }
            }
        }
    }

    /// The Go files directly in a folder.
    fn package(&self, at: &str) -> impl Iterator<Item = usize> + '_ {
        self.inside
            .get(at)
            .into_iter()
            .flatten()
            .copied()
            .filter(|at| self.files[*at].lang() == Lang::Go)
    }

    /// The package an import path names, where one of the tree's modules holds
    /// it.
    fn go_package(&self, written: &str) -> Vec<usize> {
        self.go
            .iter()
            .filter_map(|(at, name)| {
                let rest = written.strip_prefix(name)?;
                (rest.is_empty() || rest.starts_with('/')).then_some((*at, rest))
            })
            .filter_map(|(at, rest)| program::from_root(at, rest))
            .flat_map(|path| self.package(&path).collect::<Vec<usize>>())
            .filter(|at| self.files[*at].kind() != FileKind::Test)
            .collect()
    }

    /// The packages of a Go module that is a library, which is one whose own
    /// folder holds a package and no program. All but the internal ones are
    /// there for somebody else's module to import.
    pub fn public_packages(&self) -> Vec<usize> {
        let mut found = Vec::new();
        for (at, _) in &self.go {
            let mut own = self
                .package(at)
                .filter(|at| self.files[*at].kind() != FileKind::Test)
                .peekable();
            let is_library = own.peek().is_some()
                && !own.any(|at| {
                    let outline = &self.files[at].outline;
                    outline.definitions.iter().any(|held| held.name == "main")
                });
            if is_library {
                found.extend((0..self.files.len()).filter(|near| {
                    let file = self.files[*near];
                    file.lang() == Lang::Go
                        && is_under(&file.path, at)
                        && !file.path.split('/').any(|part| part == INTERNAL)
                }));
            }
        }
        found
    }
}

/// The folder a `go.mod` is in, and the name it gives its module.
fn go_module(file: &TreeFile) -> Option<(&str, &str)> {
    if file.name() != "go.mod" {
        return None;
    }
    let name = file
        .text()
        .lines()
        .find_map(|line| line.trim().strip_prefix("module "))?;
    Some((folder(&file.path), name.trim()))
}

/// Whether a character is one a path or a module name is written with.
pub fn spells_a_path(character: char) -> bool {
    character.is_alphanumeric() || "_-./@~+:".contains(character)
}

/// The folder a path is in, and nothing for one at the root.
pub fn folder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

pub fn is_under(path: &str, folder: &str) -> bool {
    folder.is_empty()
        || path
            .strip_prefix(folder)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn last(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// A path without its extension. A name that opens with its only dot has none.
fn stem(path: &str) -> &str {
    match path.rsplit_once('.') {
        Some((stem, extension))
            if !extension.contains('/') && !stem.is_empty() && !stem.ends_with('/') =>
        {
            stem
        }
        _ => path,
    }
}

/// A module name without the extension a script may write after it. A dot
/// before anything else is part of the name.
fn stem_of_code(written: &str) -> &str {
    match written.rsplit_once('.') {
        Some((stem, "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs")) => stem,
        _ => written,
    }
}

/// Whether a path is this one, or ends in it on a whole segment.
fn is_or_ends(path: &str, end: &str) -> bool {
    path.strip_suffix(end)
        .is_some_and(|before| before.is_empty() || before.ends_with('/'))
}
