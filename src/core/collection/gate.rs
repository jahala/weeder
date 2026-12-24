//! A build gate at the top of a suite, and whether the ordinary run satisfies it.
//!
//! A gate is a condition the language itself reads: a `cfg` attribute, a build
//! constraint, a skip at the top of a module. Where nothing in the ordinary run
//! satisfies it, the suite under it is in the tree and out of the run.

use crate::core::classify::Lang;
use crate::core::collection::{Collection, Hidden, Suite};
use crate::core::settings::File;

/// A suite the file opens with a condition its own toolchain does not meet.
///
/// A build gate is configuration written inside the file it governs: the suite
/// is compiled, and run, only where the condition holds, and an ordinary run
/// sets none of the words a repository invents for itself.
pub(super) fn gated(file: &File<'_>, suites: &[Suite], into: &mut Collection) {
    let Some(suite) = suites.iter().find(|suite| suite.path == file.path) else {
        return;
    };
    let Some((line, setting, condition)) = gate(file, suite.lang) else {
        return;
    };
    if satisfied(&condition, suite.lang) {
        return;
    }
    into.hidden.push(Hidden {
        test: suite.path.clone(),
        path: file.path.to_string(),
        line,
        setting: setting.to_string(),
        named: true,
    });
}

/// How far into a file a gate may be written before it is something else. A
/// gate stands above the code, under the licence and the notes.
const GATE_DEPTH: u32 = 20;

/// The gate a file opens with: the line, what the language calls it, and the
/// condition itself.
fn gate<'a>(file: &File<'a>, lang: Lang) -> Option<(u32, &'static str, String)> {
    let last = file.mask.line_count().min(GATE_DEPTH);
    for line in 1..=last {
        match lang {
            // An inner attribute governs everything below it, and the file
            // stops accepting one at its first item.
            Lang::Rust => {
                let code = file.mask.outside_comments(line);
                let code = code.trim();
                if code.is_empty() {
                    continue;
                }
                let attribute = code.strip_prefix("#![")?;
                if let Some(condition) = inside(attribute, "cfg") {
                    return Some((line, "cfg", condition));
                }
            }
            // A build constraint is a comment, and it is one only above the
            // clause that opens the file.
            Lang::Go => {
                if file
                    .mask
                    .outside_comments(line)
                    .trim_start()
                    .starts_with("package ")
                {
                    return None;
                }
                let comment = file.mask.comments(line);
                if let Some(condition) = comment.trim_start().strip_prefix("//go:build ") {
                    return Some((line, "go:build", condition.trim().to_string()));
                }
            }
            _ => return None,
        }
    }
    None
}

/// What a call carries between its brackets, where the text opens with that
/// call. The condition of a gate is written that way in every language that has
/// one.
pub(crate) fn inside(text: &str, called: &str) -> Option<String> {
    let rest = text.trim_start().strip_prefix(called)?.trim_start();
    let rest = rest.strip_prefix('(')?;
    let mut depth = 1;
    let mut held = String::new();
    for character in rest.chars() {
        match character {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(held);
                }
            }
            _ => {}
        }
        held.push(character);
    }
    None
}

/// The words a rust toolchain sets by itself: the platform it builds for, the
/// profile it builds in, and the run being a test run. A condition written from
/// anything else is one somebody has to pass in.
const RUST_SET: &[&str] = &[
    "test",
    "unix",
    "windows",
    "target_os",
    "target_arch",
    "target_family",
    "target_env",
    "target_endian",
    "target_pointer_width",
    "target_vendor",
    "debug_assertions",
    "panic",
    "doc",
    "doctest",
    "miri",
];

/// The words a go toolchain sets by itself: the platforms it builds for, the
/// compilers, and the release it is. A term outside them is a tag somebody has
/// to pass in, and an ordinary run passes none.
const GO_SET: &[&str] = &[
    "aix",
    "android",
    "darwin",
    "dragonfly",
    "freebsd",
    "hurd",
    "illumos",
    "ios",
    "js",
    "linux",
    "nacl",
    "netbsd",
    "openbsd",
    "plan9",
    "solaris",
    "wasip1",
    "windows",
    "zos",
    "386",
    "amd64",
    "amd64p32",
    "arm",
    "armbe",
    "arm64",
    "arm64be",
    "loong64",
    "mips",
    "mipsle",
    "mips64",
    "mips64le",
    "mips64p32",
    "mips64p32le",
    "ppc",
    "ppc64",
    "ppc64le",
    "riscv",
    "riscv64",
    "s390",
    "s390x",
    "sparc",
    "sparc64",
    "wasm",
    "unix",
    "cgo",
    "gc",
    "gccgo",
    "race",
    "msan",
    "asan",
    "boringcrypto",
];

/// Whether an ordinary run meets the condition a file is gated on.
fn satisfied(condition: &str, lang: Lang) -> bool {
    match lang {
        // A negation is a condition weeder will not claim to have followed, so
        // one is read as met rather than as a suite nobody runs.
        Lang::Rust => {
            let words = words_of(condition);
            words.iter().any(|word| word == "not")
                || words.iter().any(|word| RUST_SET.contains(&word.as_str()))
        }
        Lang::Go => constraint(condition).unwrap_or(true),
        _ => true,
    }
}

/// The bare words of a condition, without what its strings hold: a feature is
/// named in a string, and that name is the repository's own rather than one the
/// toolchain knows.
fn words_of(condition: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut quoted = false;
    for run in condition.split('"') {
        if !quoted {
            words.extend(
                run.split(|character: char| !(character.is_alphanumeric() || character == '_'))
                    .filter(|word| !word.is_empty())
                    .map(ToString::to_string),
            );
        }
        quoted = !quoted;
    }
    words
}

/// Whether a build constraint holds for a run that passes no tags of its own:
/// every word the toolchain sets is taken as met and every other word as unset.
/// `None` where the expression is not one weeder can read.
fn constraint(text: &str) -> Option<bool> {
    let mut tokens = text.split_whitespace().flat_map(split_operators).peekable();
    let value = disjunction(&mut tokens)?;
    tokens.next().is_none().then_some(value)
}

/// One word of a constraint as its own tokens, so `!a&&(b)` reads the same as
/// `! a && ( b )`.
fn split_operators(word: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut held = String::new();
    let mut characters = word.chars().peekable();
    while let Some(character) = characters.next() {
        let operator = match character {
            '(' | ')' | '!' => Some(character.to_string()),
            '&' if characters.peek() == Some(&'&') => {
                characters.next();
                Some("&&".to_string())
            }
            '|' if characters.peek() == Some(&'|') => {
                characters.next();
                Some("||".to_string())
            }
            _ => None,
        };
        match operator {
            Some(operator) => {
                if !held.is_empty() {
                    found.push(std::mem::take(&mut held));
                }
                found.push(operator);
            }
            None => held.push(character),
        }
    }
    if !held.is_empty() {
        found.push(held);
    }
    found
}

type Words<I> = std::iter::Peekable<I>;

fn disjunction<I: Iterator<Item = String>>(words: &mut Words<I>) -> Option<bool> {
    let mut value = conjunction(words)?;
    while words.peek().is_some_and(|word| word == "||") {
        words.next();
        value = conjunction(words)? || value;
    }
    Some(value)
}

fn conjunction<I: Iterator<Item = String>>(words: &mut Words<I>) -> Option<bool> {
    let mut value = term(words)?;
    while words.peek().is_some_and(|word| word == "&&") {
        words.next();
        value = term(words)? && value;
    }
    Some(value)
}

fn term<I: Iterator<Item = String>>(words: &mut Words<I>) -> Option<bool> {
    match words.next()?.as_str() {
        "!" => Some(!term(words)?),
        "(" => {
            let value = disjunction(words)?;
            (words.next()? == ")").then_some(value)
        }
        ")" | "&&" | "||" => None,
        tag => Some(GO_SET.contains(&tag) || tag.starts_with("go1.")),
    }
}
