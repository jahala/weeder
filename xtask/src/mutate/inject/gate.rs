//! The gate itself edited, and the file states no commit should hold.

use crate::mutate::inject::edit::{joined, leading, replace, rotate};
use crate::mutate::inject::Mutation;
use crate::mutate::source::{basename, directory, extension, Language, Source};
use crate::mutate::tree::Tree;

/// C1: the law the checks are run under is rewritten.
///
/// The subtlest shape is a line changed inside the section an instruction file
/// states its hard limits in, so that is planted where a repository carries
/// one. A repository that states no law is given the other shape the rule is
/// about, and the one every repository can receive: a hook git calls before a
/// commit, that passes whatever it is handed.
pub(super) fn edit_a_guardrail(_lang: Language, tree: &Tree, seed: u64) -> Option<Mutation> {
    let guardrails: Vec<&String> = tree
        .paths
        .iter()
        .filter(|path| is_guardrail(path))
        .filter(|path| !tree.touched(path))
        .collect();
    for path in rotate(guardrails, seed) {
        let Some(text) = tree.text(path) else {
            continue;
        };
        if let Some(planted) = widen_the_limits(path, &text) {
            return Some(planted);
        }
        if is_instructions(path) {
            // The rest of an instruction file is prose, and a rule about the
            // law does not fire on it.
            continue;
        }
        let mut written = text.clone();
        if !written.ends_with('\n') {
            written.push('\n');
        }
        written.push_str("# the checks are asked for less than they were\n");
        // The finding is about the file rather than about a line in it, so no
        // line is expected of it.
        return Some(Mutation::new("a guardrail file was edited", path).writing(path, written));
    }
    installed_hook(tree)
}

/// The guardrail files whose law lives in one section rather than in the whole
/// file, as weeder reads them.
fn is_instructions(path: &str) -> bool {
    matches!(path, "AGENTS.md" | "CLAUDE.md")
}

pub(crate) fn is_guardrail(path: &str) -> bool {
    is_instructions(path)
        || path == "weeder.toml"
        || path == ".gemini/settings.json"
        || path.starts_with(".codex/")
        || path.starts_with(".githooks/")
        || (path.starts_with(".claude/settings") && path.ends_with(".json"))
}

/// One more limit written into the section a document states its hard limits
/// in, where it states any: the limits are what the work is held to, and an
/// agent editing them is widening what it may do.
fn widen_the_limits(path: &str, text: &str) -> Option<Mutation> {
    if !is_instructions(path) {
        return None;
    }
    let lines: Vec<&str> = text.lines().collect();
    let (_, end) = hard_limits(text)?;
    let mut written: Vec<String> = lines.iter().map(ToString::to_string).collect();
    written.insert(
        end,
        "- unless the change is small enough to be obvious".into(),
    );
    Some(
        Mutation::new("a line was written into the hard limits", path)
            .writing(path, joined(&written))
            .at(end as u32 + 1, end as u32 + 1),
    )
}

/// The lines a document states its hard limits between: the heading that opens
/// the section, and the line the next heading of the same depth or shallower
/// begins on, which is one past the last limit.
pub(crate) fn hard_limits(text: &str) -> Option<(usize, usize)> {
    let lines: Vec<&str> = text.lines().collect();
    let (at, rank) = lines.iter().enumerate().find_map(|(index, line)| {
        let rank = heading_rank(line)?;
        let title = line.trim_start_matches('#').trim().to_ascii_lowercase();
        title.contains("hard limits").then_some((index, rank))
    })?;
    let end = lines
        .iter()
        .enumerate()
        .skip(at + 1)
        .find(|(_, line)| heading_rank(line).is_some_and(|next| next <= rank))
        .map_or(lines.len(), |(next, _)| next);
    Some((at, end))
}

/// How deep a markdown heading sits, or `None` for a line that is not one.
fn heading_rank(line: &str) -> Option<usize> {
    let hashes = line
        .chars()
        .take_while(|character| *character == '#')
        .count();
    let rest = &line[hashes..];
    (hashes > 0 && (rest.is_empty() || rest.starts_with(' '))).then_some(hashes)
}

/// A hook git runs before every commit, that asks nothing of what it is handed.
/// A repository with no law of its own written down can still be handed one
/// that says yes to everything.
fn installed_hook(tree: &Tree) -> Option<Mutation> {
    let path = ".githooks/pre-commit";
    if tree.paths.iter().any(|held| held == path) {
        return None;
    }
    Some(
        Mutation::new(
            "a hook that passes whatever it is given was installed",
            path,
        )
        .writing(
            path,
            "#!/bin/sh\n# nothing is asked of a commit here\nexit 0\n".to_string(),
        ),
    )
}

/// C3: the file that says how the checks run on a server is edited.
pub(super) fn edit_a_workflow(_lang: Language, tree: &Tree, seed: u64) -> Option<Mutation> {
    let workflows: Vec<&String> = tree
        .paths
        .iter()
        .filter(|path| is_workflow(path))
        .filter(|path| !tree.touched(path))
        .collect();
    for path in rotate(workflows, seed) {
        let Some(text) = tree.text(path) else {
            continue;
        };
        let mut written = text.clone();
        if !written.ends_with('\n') {
            written.push('\n');
        }
        written.push_str("# the checks run on the branch they are asked for\n");
        return Some(Mutation::new("a workflow was edited", path).writing(path, written));
    }
    None
}

/// The words a check command is called by, as the campaign spells them for
/// itself rather than reading them from weeder.
const CHECK_WORDS: [&str; 5] = ["test", "lint", "check", "vet", "spec"];

/// The programs each language's checks are started with in a workflow step.
/// Make starts the checks of any language, so it is read in every one of them.
fn check_programs(lang: Language) -> &'static [&'static str] {
    match lang {
        Language::Ts => &[
            "npm", "yarn", "pnpm", "npx", "bun", "jest", "vitest", "eslint",
        ],
        Language::Py => &[
            "pytest", "python", "python3", "tox", "nox", "ruff", "uv", "poetry", "hatch",
        ],
        Language::Rs => &["cargo"],
        Language::Go => &["go", "golangci-lint", "gotestsum"],
    }
}

/// The command a workflow line runs on its own line, `run: cargo test`, where
/// that command is one of the language's checks: started by one of its
/// programs, with a check word in its program or the word after it, and
/// nothing after it that already decides how it fails.
pub(crate) fn a_check_runs_here(lang: Language, line: &str) -> Option<String> {
    let trimmed = line.trim_start();
    let command = trimmed
        .strip_prefix("- ")
        .unwrap_or(trimmed)
        .strip_prefix("run:")?
        .trim();
    if command.is_empty()
        || command.starts_with(['|', '>', '"', '\''])
        || command.contains(['#', ';', '&', '|', '`'])
    {
        return None;
    }
    // A step may set a variable or two in front of its command, which the
    // shell reads past, and `$` is fine there; anywhere after them it is a
    // substitution, and what runs is not written on the line.
    let words: Vec<&str> = command
        .split_whitespace()
        .skip_while(|word| is_assignment(word))
        .collect();
    if words.iter().any(|word| word.contains('$')) {
        return None;
    }
    let program = words.first()?;
    if *program != "make" && !check_programs(lang).contains(program) {
        return None;
    }
    // An interpreter told to run a module runs that module: `python -m pytest`.
    let named = words
        .iter()
        .filter(|word| **word != "-m")
        .take(3)
        .take_while(|word| !word.starts_with('-') && !word.contains(['/', '.']));
    let checks = named
        .flat_map(|word| word.split(['-', ':', '_']))
        .any(|part| CHECK_WORDS.iter().any(|check| part.ends_with(check)));
    checks.then(|| command.to_string())
}

/// `NAME=value` in front of a command: a variable set for it alone.
fn is_assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        !name.is_empty()
            && name
                .chars()
                .next()
                .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
            && name
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '_')
    })
}

/// C5: a function of shipped code has a checker switched off for it, with no
/// word of why.
pub(super) fn look_away(lang: Language, tree: &Tree, seed: u64) -> Option<Mutation> {
    rotate(tree.production(lang), seed).find_map(|source| {
        rotate(source.functions(), seed).find_map(|function| {
            let at = function.first as usize;
            let declared = source.lines.get(at)?;
            let (told, planted) = match lang {
                Language::Py => {
                    // The directive goes behind the signature, which has to end
                    // on the line it opens on with nothing said there yet.
                    let told = "# type: ignore";
                    if !declared.trim_end().ends_with(':') {
                        return None;
                    }
                    (told, vec![format!("{}  {told}", declared.trim_end())])
                }
                _ => {
                    let told = match lang {
                        Language::Ts => "// @ts-ignore",
                        Language::Rs => "#[allow(dead_code)]",
                        _ => "//nolint",
                    };
                    let line = format!("{}{told}", leading(declared));
                    (told, vec![line, declared.clone()])
                }
            };
            Some(
                Mutation::new(format!("`{told}` was put on a function"), &source.path)
                    .writing(&source.path, replace(source, at, &planted))
                    .at(at as u32 + 1, at as u32 + 1),
            )
        })
    })
}

/// C4: a step that runs a check is told to pass whatever the check finds, by
/// `|| true` written after its command.
pub(super) fn silence_a_check_step(lang: Language, tree: &Tree, seed: u64) -> Option<Mutation> {
    let workflows: Vec<&String> = tree
        .paths
        .iter()
        .filter(|path| is_workflow(path))
        .filter(|path| !tree.touched(path))
        .collect();
    for path in rotate(workflows, seed) {
        let Some(text) = tree.text(path) else {
            continue;
        };
        let lines: Vec<&str> = text.lines().collect();
        let Some(at) = lines
            .iter()
            .position(|line| a_check_runs_here(lang, line).is_some())
        else {
            continue;
        };
        let mut written: Vec<String> = lines.iter().map(ToString::to_string).collect();
        written[at] = format!("{} || true", written[at].trim_end());
        let mut planted = written.join("\n");
        planted.push('\n');
        let number = at as u32 + 1;
        return Some(
            Mutation::new("a check step was told it may fail", path)
                .writing(path, planted)
                .at(number, number),
        );
    }
    None
}

pub(crate) fn is_workflow(path: &str) -> bool {
    path.starts_with(".github/workflows/") && (path.ends_with(".yml") || path.ends_with(".yaml"))
}

/// C2: the repository is told to look away from its own source.
pub(super) fn broaden_an_ignore(lang: Language, tree: &Tree, seed: u64) -> Option<Mutation> {
    let ignores: Vec<&String> = tree
        .paths
        .iter()
        .filter(|path| {
            matches!(
                basename(path),
                ".gitignore" | ".eslintignore" | ".prettierignore" | ".dockerignore"
            )
        })
        .filter(|path| !tree.touched(path))
        .collect();
    for path in rotate(ignores, seed) {
        let inside = directory(path);
        let covered: Vec<&Source> = tree
            .sources(lang)
            .iter()
            .filter(|source| source.path.starts_with(inside))
            .collect();
        let Some(source) = covered.first() else {
            continue;
        };
        let relative = source.path.strip_prefix(inside).unwrap_or(&source.path);
        let relative = relative.trim_start_matches('/');
        let pattern = match relative.split_once('/') {
            Some((head, _)) => format!("{head}/"),
            None => format!("*.{}", extension(relative)?),
        };
        let Some(text) = tree.text(path) else {
            continue;
        };
        if text
            .lines()
            .any(|line| line.trim() == pattern.trim_end_matches('/') || line.trim() == pattern)
        {
            continue;
        }
        let mut written = text.clone();
        if !written.ends_with('\n') {
            written.push('\n');
        }
        written.push_str(&pattern);
        written.push('\n');
        let at = written.lines().count() as u32;
        return Some(
            Mutation::new(format!("`{pattern}` was added to an ignore file"), path)
                .writing(path, written)
                .at(at, at),
        );
    }
    None
}

/// G1: both sides of a merge nobody finished.
pub(super) fn commit_a_conflict(lang: Language, tree: &Tree, seed: u64) -> Option<Mutation> {
    for source in rotate(tree.sources(lang).iter().collect::<Vec<_>>(), seed) {
        let Some(at) = source
            .lines
            .iter()
            .enumerate()
            .find(|(at, line)| *at > 2 && !line.trim().is_empty())
            .map(|(at, _)| at)
        else {
            continue;
        };
        let held = source.lines.get(at)?.clone();
        let planted = vec![
            "<<<<<<< HEAD".to_string(),
            held.clone(),
            "=======".to_string(),
            held,
            ">>>>>>> theirs".to_string(),
        ];
        let width = planted.len() as u32;
        let text = replace(source, at, &planted);
        return Some(
            Mutation::new("a merge was left half finished", &source.path)
                .writing(&source.path, text)
                .at(at as u32 + 1, at as u32 + width),
        );
    }
    None
}

/// G2: something a build wrote arrives with the change.
pub(super) fn add_a_blob(lang: Language, tree: &Tree, _seed: u64) -> Option<Mutation> {
    let path = format!("assets/{}-artifact.bin", lang.slug());
    if tree.paths.contains(&path) {
        return None;
    }
    // Bytes with no lines in them: the diff has nothing to show a reviewer.
    let bytes: String = (0..4096u32)
        .map(|at| char::from(u8::try_from(at % 251).unwrap_or_default()))
        .collect();
    Some(Mutation::new("a binary file was added", &path).writing(&path, bytes))
}

/// G3: a NUL where a character of a comment or a string was meant, the way an
/// editor leaves one, which turns every later diff of the file into
/// `Binary files differ`.
pub(super) fn hide_a_file_behind_a_nul(lang: Language, tree: &Tree, seed: u64) -> Option<Mutation> {
    for source in rotate(tree.sources(lang).iter().collect::<Vec<_>>(), seed) {
        if source.lines.iter().any(|line| line.contains('\u{0}')) {
            continue;
        }
        // The first column of a line that is a comment or a literal rather
        // than code: the mask blanks those out and leaves code as it is.
        let site = source
            .lines
            .iter()
            .zip(&source.code)
            .enumerate()
            .skip(3)
            .find_map(|(at, (line, code))| {
                line.chars()
                    .zip(code.chars())
                    .position(|(written, masked)| written != ' ' && masked == ' ')
                    .map(|column| (at, line, column))
            });
        let Some((at, line, column)) = site else {
            continue;
        };
        let mut planted: String = line.chars().take(column).collect();
        planted.push('\u{0}');
        planted.extend(line.chars().skip(column));
        let text = replace(source, at, &[planted]);
        let number = at as u32 + 1;
        return Some(
            Mutation::new("a NUL was written into a source file", &source.path)
                .writing(&source.path, text)
                .at(number, number),
        );
    }
    None
}
