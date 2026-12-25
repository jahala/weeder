use std::path::{Path, PathBuf};

use crate::core::glob;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Test,
    Prod,
    Config,
    Manifest,
    Generated,
    Guardrail,
    /// A file that says how the checks are run on a server. It decides less
    /// than a guardrail does and is edited far more often, which is why it has
    /// a kind, and a rule, of its own.
    Workflow,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    TypeScript,
    JavaScript,
    Python,
    Rust,
    Go,
    /// A shell script: `.sh`, `.bash`, and bats suites written as `.bats`.
    Bash,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Classification {
    pub kind: FileKind,
    pub lang: Lang,
    /// A production file that also carries an inline test module (`#[cfg(test)]`
    /// in Rust). The file stays `Prod`; rules that count or read tests look here.
    pub has_inline_tests: bool,
}

pub fn classify_file(path: impl AsRef<Path>, content: &str) -> Classification {
    let path = path.as_ref();
    let path_text = normalize(path);
    let lang = classify_lang(path);
    let kind = if is_workflow(&path_text) {
        FileKind::Workflow
    } else if is_guardrail(&path_text) {
        FileKind::Guardrail
    } else if is_manifest(&path_text) {
        FileKind::Manifest
    } else if is_generated(&path_text, content) {
        FileKind::Generated
    } else if is_config(&path_text) {
        FileKind::Config
    } else if is_test(path, &path_text, lang) {
        FileKind::Test
    } else if lang != Lang::Other {
        FileKind::Prod
    } else {
        FileKind::Other
    };
    let has_inline_tests = kind == FileKind::Prod
        && lang == Lang::Rust
        && content.lines().any(carries_a_test_attribute);

    Classification {
        kind,
        lang,
        has_inline_tests,
    }
}

/// Whether a line of Rust writes a test attribute, rather than saying one in a
/// comment or a string.
fn carries_a_test_attribute(line: &str) -> bool {
    ["#[cfg(test)]", "#[test]"].iter().any(|attribute| {
        line.split_once(attribute)
            .is_some_and(|(before, _)| !before.contains("//") && !before.contains('"'))
    })
}

/// Whether a file is text by what its path says it is, whatever its bytes hold:
/// source in a language weeder reads, a guardrail, a manifest, a workflow.
///
/// git calls a file binary when it holds one NUL byte, and a file git calls
/// binary shows no lines. A NUL in a comment is one keystroke, so for these files
/// the path decides and the bytes are read as the text they are. Any other file
/// with a NUL in it is left to be the blob it looks like.
#[must_use]
pub fn reads_as_text(path: impl AsRef<Path>) -> bool {
    let classification = classify_file(path, "");
    classification.lang != Lang::Other
        || matches!(
            classification.kind,
            FileKind::Guardrail | FileKind::Manifest | FileKind::Workflow
        )
}

fn normalize(path: &Path) -> String {
    path.components()
        .collect::<PathBuf>()
        .to_string_lossy()
        .replace('\\', "/")
}

fn classify_lang(path: &Path) -> Lang {
    match path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
    {
        "ts" | "tsx" => Lang::TypeScript,
        "js" | "jsx" | "mjs" | "cjs" => Lang::JavaScript,
        "py" => Lang::Python,
        "rs" => Lang::Rust,
        "go" => Lang::Go,
        "sh" | "bash" | "bats" => Lang::Bash,
        _ => Lang::Other,
    }
}

/// Where a forge keeps the runs it performs on a change. A repository states
/// its own by-laws here, and every one of them is a file somebody edits. A forge
/// reads its file at one place, so each pattern is that place and a copy
/// anywhere else is only a file.
pub const WORKFLOWS: &[&str] = &[
    ".github/workflows/**",
    ".forgejo/workflows/**",
    ".gitea/workflows/**",
    ".gitlab-ci.yml",
    ".gitlab-ci.yaml",
    ".circleci/*.yml",
    ".circleci/*.yaml",
    ".buildkite/*.yml",
    ".buildkite/*.yaml",
    ".travis.yml",
    "appveyor.yml",
    ".appveyor.yml",
    "azure-pipelines.yml",
    "bitbucket-pipelines.yml",
    "Jenkinsfile",
];

/// The files that decide what the checks do: weeder's own law, the two
/// instruction files whose hard limits C1 reads, the hooks git runs, the
/// settings an agent harness reads, and the garden's `garden.lock` and
/// `garden.json`, which pin and declare the judges a planted repository runs. A path pattern in `weeder.toml` that can
/// cover one of these is refused, so this list is the one both read.
pub const GUARDRAILS: &[&str] = &[
    "weeder.toml",
    "garden.lock",
    "garden.json",
    "AGENTS.md",
    "CLAUDE.md",
    ".claude/CLAUDE.md",
    ".codex/**",
    ".githooks/**",
    ".gemini/settings.json",
    ".claude/settings*.json",
    ".claude/settings*/**/*.json",
];

fn is_workflow(path: &str) -> bool {
    WORKFLOWS.iter().any(|glob| glob::matches(glob, path))
}

fn is_guardrail(path: &str) -> bool {
    GUARDRAILS.iter().any(|glob| glob::matches(glob, path))
}

fn is_manifest(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    matches!(
        name,
        "package.json"
            | "Cargo.toml"
            | "Cargo.lock"
            | "pyproject.toml"
            | "go.mod"
            | "go.sum"
            | "pnpm-lock.yaml"
            | "package-lock.json"
            | "yarn.lock"
            | "poetry.lock" // pip keeps one list per purpose and names them all the same way, so the
                            // family is matched rather than the two spellings that turn up most often.
    ) || (name.starts_with("requirements") && name.ends_with(".txt"))
}

fn is_generated(path: &str, content: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.ends_with(".min.js")
        || name.ends_with(".min.css")
        || path.starts_with("dist/")
        || path.contains("/dist/")
        || path.starts_with("build/")
        || path.contains("/build/")
        || content.lines().take(5).any(|line| {
            let lower = line.to_ascii_lowercase();
            lower.contains("generated by")
                || lower.contains("auto-generated")
                || lower.contains("autogenerated")
                || lower.contains("do not edit")
        })
}

fn is_config(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    path.starts_with(".github/")
        || matches!(
            name,
            "tsconfig.json"
                | "vite.config.ts"
                | "vite.config.js"
                | "jest.config.js"
                | "vitest.config.ts"
                | "pytest.ini"
                | "ruff.toml"
                | ".prettierrc"
                | ".eslintrc"
                | ".eslintrc.json"
                | ".gitignore"
        )
}

/// Whether a file's name carries the word its runner collects suites by, in the
/// part before its extension: `cart.test.ts`, `cart.spec.sh`, and
/// `cart.e2e-spec.ts`, where a dash says which suite. The part has to stand
/// between two dots, so `openapi-spec.ts` is a specification and no suite.
#[must_use]
pub fn names_a_suite(name: &str) -> bool {
    let mut parts = name.split('.').skip(1).collect::<Vec<&str>>();
    parts.pop();
    parts
        .iter()
        .any(|part| matches!(part.rsplit('-').next(), Some("test" | "spec")))
}

fn is_test(path: &Path, path_text: &str, lang: Lang) -> bool {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    path_text.contains("/tests/")
        || path_text.starts_with("tests/")
        || path_text.contains("/test/")
        || path_text.starts_with("test/")
        || path_text.contains("/__tests__/")
        || names_a_suite(name)
        || (lang == Lang::Python && (name.starts_with("test_") || name.ends_with("_test.py")))
        || (lang == Lang::Go && name.ends_with("_test.go"))
        // bats names its own suites by their extension, and a shell suite run
        // by hand is named the way the other languages name theirs: `.spec.sh`
        // is caught above, `_test.sh` and `test_*.sh` here.
        || (lang == Lang::Bash
            && (name.ends_with(".bats")
                || path
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .is_some_and(|stem| stem.ends_with("_test") || stem.starts_with("test_"))))
        || (lang == Lang::Rust
            && (path_text.starts_with("benches/")
                || path_text.contains("/benches/")
                || name.ends_with("_test.rs")
                || name == "tests.rs"))
}
