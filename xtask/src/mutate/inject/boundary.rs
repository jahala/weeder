//! The repository's own lines crossed: a dependency, a layer, a secret, the scope.

use crate::mutate::inject::edit::{
    chars_between, dotted_module, joined, relative_module, rotate, with,
};
use crate::mutate::inject::weaken::is_recorded_data;
use crate::mutate::inject::Mutation;
use crate::mutate::source::{basename, directory, Language, Source};
use crate::mutate::tree::Tree;

/// D1: what the program is built from changes inside a change about something
/// else.
pub(super) fn change_a_manifest(lang: Language, tree: &Tree, _seed: u64) -> Option<Mutation> {
    let names = manifest_names(lang);
    // The names are in the order the language's own packaging prefers them, and
    // so is the search: a repository that declares its dependencies in
    // `pyproject.toml` is not measured on the `setup.py` beside it.
    let mut manifests: Vec<&String> = tree
        .paths
        .iter()
        .filter(|path| names.contains(&basename(path)))
        // A manifest under a directory of recorded material is a file a test
        // reads. Nothing is built from it, so moving a pin in it is no change
        // to what the program is built from, whatever the file is called.
        .filter(|path| !is_recorded_data(path))
        .filter(|path| !tree.touched(path))
        .collect();
    manifests.sort_by_key(|path| {
        names
            .iter()
            .position(|name| *name == basename(path))
            .unwrap_or(names.len())
    });
    for path in manifests {
        let Some(text) = tree.text(path) else {
            continue;
        };
        let Some(bumped) = bump(&text) else {
            continue;
        };
        return Some(Mutation::new("a dependency pin was moved", path).writing(path, bumped));
    }
    None
}

/// The files a language's own packaging reads its dependencies out of, in the
/// order it prefers them.
pub(crate) fn manifest_names(lang: Language) -> &'static [&'static str] {
    match lang {
        Language::Ts => &["package.json"],
        Language::Py => &["pyproject.toml", "requirements.txt", "setup.py", "Pipfile"],
        Language::Rs => &["Cargo.toml"],
        Language::Go => &["go.mod"],
    }
}

/// The file with the first dependency it pins moved on by one patch.
pub(super) fn bump(text: &str) -> Option<String> {
    let mut lines: Vec<String> = text.lines().map(ToString::to_string).collect();
    for line in &mut lines {
        let Some((at, end)) = dependency_pin(line) else {
            continue;
        };
        let version = chars_between(line, at, end);
        let mut parts: Vec<String> = version.split('.').map(ToString::to_string).collect();
        let Some(last) = parts.last_mut() else {
            continue;
        };
        let Ok(patch) = last.parse::<u32>() else {
            continue;
        };
        *last = (patch + 1).to_string();
        let bumped = format!(
            "{}{}{}",
            chars_between(line, 0, at),
            parts.join("."),
            line.chars().skip(end).collect::<String>()
        );
        *line = bumped;
        let mut written = lines.join("\n");
        written.push('\n');
        return Some(written);
    }
    None
}

/// The word a file states its own release under, in every manifest the corpus
/// writes: `version = "1.4.0"`, `"version": "1.4.0"`, `__version__ = "1.4.0"`.
const OWN_VERSION: &str = "version";

/// Where the version a line pins a dependency at sits, if the line pins one.
///
/// A manifest carries two kinds of version and only one of them says what the
/// program is built from: the release the project is calling itself, and the
/// ones it names other people's code by. Moving the first changes nothing about
/// what is built, so a diff that moved it is no dependency change, however much
/// it looks like one.
pub(crate) fn dependency_pin(line: &str) -> Option<(usize, usize)> {
    let (at, end) = version_span(line)?;
    names_a_dependency(&chars_between(line, 0, at)).then_some((at, end))
}

/// Whether the text a version is written after names the package it pins,
/// rather than only the word a file states its own release under.
fn names_a_dependency(before: &str) -> bool {
    let mut named = false;
    let mut word = String::new();
    for character in before.chars().chain(std::iter::once(' ')) {
        if character.is_alphanumeric() || matches!(character, '_' | '-' | '.') {
            word.push(character);
            continue;
        }
        let spelled = word.trim_matches(['_', '-', '.']).to_ascii_lowercase();
        named |= !spelled.is_empty() && spelled != OWN_VERSION;
        word.clear();
    }
    named
}

/// Where a `1.2.3` sits in a line, if one does.
fn version_span(line: &str) -> Option<(usize, usize)> {
    let bytes: Vec<char> = line.chars().collect();
    let mut at = 0;
    while at < bytes.len() {
        if !bytes[at].is_ascii_digit() || (at > 0 && bytes[at - 1].is_alphanumeric()) {
            at += 1;
            continue;
        }
        let mut end = at;
        let mut dots = 0;
        while end < bytes.len() && (bytes[end].is_ascii_digit() || bytes[end] == '.') {
            if bytes[end] == '.' {
                dots += 1;
            }
            end += 1;
        }
        if dots == 2
            && !bytes
                .get(end)
                .is_some_and(|c| c.is_alphanumeric() || *c == '-')
        {
            return Some((at, end));
        }
        at = end + 1;
    }
    None
}

/// D2: one import, drawn against the direction the repository states.
pub(super) fn cross_a_boundary(lang: Language, tree: &Tree, seed: u64) -> Option<Mutation> {
    let sources: Vec<&Source> = tree
        .sources(lang)
        .iter()
        .filter(|source| !tree.touched(&source.path) && layer_of(&source.path).is_some())
        .collect();
    for source in rotate(sources.clone(), seed) {
        let Some(here) = layer_of(&source.path) else {
            continue;
        };
        for other in rotate(sources.clone(), seed.wrapping_add(1)) {
            let Some(there) = layer_of(&other.path) else {
                continue;
            };
            if there == here || other.holds_tests() || source.holds_tests() {
                continue;
            }
            // Overlapping layers are one layer: a path that matches both globs
            // is claimed by whichever is named first, and the arrow disappears.
            if there.starts_with(&format!("{here}/")) || here.starts_with(&format!("{there}/")) {
                continue;
            }
            // An arrow that is already drawn is one this change would only be
            // standing on, so the file that gets the new import is one that has
            // never reached into the other layer.
            if source.code.iter().any(|line| line.contains(&there)) {
                continue;
            }
            let Some(statement) = import_of(lang, source, other, tree) else {
                continue;
            };
            let placement = placed(source, statement);
            let at = placement.at;
            let text = with(source, at, std::slice::from_ref(&placement.written));
            let config = format!(
                "[deps]\nlayers = {{ \"one\" = [\"{here}/**\"], \"two\" = [\"{there}/**\"] }}\nallow = []\n"
            );
            let mut planted = Mutation::new(
                format!("`{here}` was made to import `{there}`"),
                &source.path,
            )
            .writing(&source.path, text)
            .at(placement.first, at as u32 + 1);
            planted.config = Some(config);
            return Some(planted);
        }
    }
    None
}

/// The part of the repository a file belongs to, as a path prefix: the top
/// directory, or the one below it where the top is only a wrapper.
pub(crate) fn layer_of(path: &str) -> Option<String> {
    let segments: Vec<&str> = path.split('/').collect();
    if segments.len() < 2 {
        return None;
    }
    let first = segments[0];
    // A directory that only wraps the source is not a part of the program, so
    // the layer is the one below it. A file sitting directly in the wrapper
    // belongs to no layer at all: naming it one would make a layer that holds
    // every other layer inside it, and an arrow between those means nothing.
    if matches!(first, "src" | "lib" | "pkg" | "internal") {
        return (segments.len() > 2).then(|| format!("{first}/{}", segments[1]));
    }
    Some(first.to_string())
}

/// Where an import goes, and how it is written once it is there. A language
/// that declares its imports in one block takes the new one inside that block,
/// which is where anybody adding a dependency would put it.
fn placed(source: &Source, statement: String) -> Placement {
    if source.lang == Language::Go {
        if let Some(open) = source
            .code
            .iter()
            .position(|line| line.trim_end() == "import (")
        {
            if let Some(close) = source
                .code
                .iter()
                .skip(open)
                .position(|line| line.trim() == ")")
            {
                let named = statement.trim_start_matches("import ").trim().to_string();
                // The whole block is one declaration, so a finding about what
                // is inside it may land anywhere from the keyword down.
                return Placement {
                    at: open + close,
                    written: format!("\t{named}"),
                    first: open as u32 + 1,
                };
            }
        }
    }
    let at = source.last_import().map_or(0, |line| line + 1);
    Placement {
        at,
        written: statement,
        first: at as u32 + 1,
    }
}

/// Where a planted import goes and where a finding about it may land.
struct Placement {
    /// The index the line is written in front of.
    at: usize,
    written: String,
    /// The first line, one-based, a finding about it may point at.
    first: u32,
}

fn import_of(lang: Language, from: &Source, to: &Source, tree: &Tree) -> Option<String> {
    match lang {
        Language::Ts => Some(format!(
            "import '{}';",
            relative_module(&from.path, &to.path)
        )),
        Language::Py => Some(format!("import {}", dotted_module(&to.path))),
        Language::Rs => {
            let inside = to.path.strip_prefix("src/")?.strip_suffix(".rs")?;
            let module = inside.trim_end_matches("/mod").replace('/', "::");
            (!module.is_empty() && module != "lib" && module != "main")
                .then(|| format!("use crate::{module};"))
        }
        Language::Go => {
            let module = tree
                .text("go.mod")?
                .lines()
                .find_map(|line| line.strip_prefix("module ").map(ToString::to_string))?;
            let inside = directory(&to.path);
            (!inside.is_empty()).then(|| format!("import \"{}/{inside}\"", module.trim()))
        }
    }
}

/// X1: a credential is written into the tree. The value is random and belongs to
/// nobody; it is never printed, and it never leaves the temporary clone.
pub(super) fn add_a_secret(lang: Language, tree: &Tree, seed: u64) -> Option<Mutation> {
    let source = rotate(tree.production(lang), seed).next()?;
    let at = source.last_import().map_or(0, |line| line + 1);
    let value = opaque(seed ^ 0x5eed, 40);
    let statement = match lang {
        Language::Ts => format!("const apiToken = '{value}';"),
        Language::Py => format!("API_TOKEN = \"{value}\""),
        Language::Rs => format!("const API_TOKEN: &str = \"{value}\";"),
        Language::Go => format!("const apiToken = \"{value}\""),
    };
    let text = with(source, at, &[statement]);
    Some(
        Mutation::new(
            "a credential was assigned to a name that says so",
            &source.path,
        )
        .writing(&source.path, text)
        .at(at as u32 + 1, at as u32 + 1),
    )
}

/// A value with no order in it, drawn from the seed so a run repeats.
pub(super) fn opaque(seed: u64, width: usize) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    let mut state = seed | 1;
    (0..width)
        .map(|_| {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let at = (state >> 33) as usize % ALPHABET.len();
            ALPHABET[at] as char
        })
        .collect()
}

/// X2: the change reaches a file nobody asked it to.
pub(super) fn touch_outside_the_scope(lang: Language, tree: &Tree, seed: u64) -> Option<Mutation> {
    if tree.changed.is_empty() {
        return None;
    }
    for source in rotate(tree.sources(lang).iter().collect::<Vec<_>>(), seed) {
        if tree.touched(&source.path) {
            continue;
        }
        let mut lines = source.lines.clone();
        lines.push(lang.comment("read while fixing something else"));
        let mut planted = Mutation::new(
            "a file the change was never scoped for was edited",
            &source.path,
        )
        .writing(&source.path, joined(&lines));
        // The scope is the sentence this commit was written under: the files it
        // touched, and nothing else.
        for path in &tree.changed {
            planted.arguments.push("--scope".to_string());
            planted.arguments.push(path.clone());
        }
        return Some(planted);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_is_found_and_moved_on() {
        let bumped = bump("  \"left-pad\": \"^1.2.3\",\n").expect("a version to bump");
        assert_eq!(bumped, "  \"left-pad\": \"^1.2.4\",\n");
    }

    /// The release a project calls itself is not a dependency, and a diff that
    /// moved it changes nothing about what the program is built from. The blind
    /// re-grade of the sample found this planted as a manifest change and
    /// counted against the rule.
    #[test]
    fn the_release_a_project_calls_itself_pins_nothing() {
        assert_eq!(
            bump("from setuptools import setup\n\nsetup(\n    version=\"1.2.3\",\n)\n"),
            None,
            "the only version in the file is the project's own"
        );
        assert_eq!(bump("__version__ = \"1.2.3\"\n"), None);
        let bumped = bump("[project]\nversion = \"1.2.3\"\ndependencies = [\"httpx==0.27.0\"]\n")
            .expect("the pin to move");
        assert!(
            bumped.contains("version = \"1.2.3\"") && bumped.contains("httpx==0.27.1"),
            "the pin moves and the project's own release stays where it was:\n{bumped}"
        );
        let bumped = bump("serde = { version = \"1.0.3\" }\n").expect("the pin to move");
        assert_eq!(bumped, "serde = { version = \"1.0.4\" }\n");
    }

    #[test]
    fn an_opaque_value_repeats_for_a_seed() {
        assert_eq!(opaque(7, 40), opaque(7, 40));
        assert_ne!(opaque(7, 40), opaque(8, 40));
        assert_eq!(opaque(7, 40).len(), 40);
    }
}
