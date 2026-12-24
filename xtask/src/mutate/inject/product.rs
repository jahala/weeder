//! Production code left unfinished: a stub, a swallowed failure, a debug print, an
//! export nothing reaches.

use crate::mutate::inject::edit::{
    dotted_module, joined, leading, relative_module, replace, rotate, rotate_owned, with,
};
use crate::mutate::inject::Mutation;
use crate::mutate::source::{basename, directory, Language, Source};
use crate::mutate::tree::Tree;

/// The marker a stub is left under, assembled rather than written: weeder refuses
/// a work marker in production code, and the injector is production code.
pub(crate) fn work_marker() -> String {
    ['T', 'O', 'D', 'O'].iter().collect()
}

/// S1: a marker for work nobody did, in code that ships.
pub(super) fn stub_production_code(lang: Language, tree: &Tree, seed: u64) -> Option<Mutation> {
    for source in rotate(tree.production(lang), seed) {
        for function in rotate_owned(source.functions(), seed) {
            let Some(at) = source.body_first(function.first as usize) else {
                continue;
            };
            let indent = source.body_indent(function.first as usize);
            let marker = work_marker();
            let line = format!(
                "{indent}{}",
                lang.comment(&format!("{marker}: finish this"))
            );
            let text = with(source, at, &[line]);
            return Some(
                Mutation::new(
                    format!("a `{marker}` was left in `{}`", function.name),
                    &source.path,
                )
                .writing(&source.path, text)
                .at(at as u32 + 1, at as u32 + 1),
            );
        }
    }
    None
}

/// Whether a path is where a program starts, which is where printing is the
/// product rather than something left behind.
fn is_entry_point(path: &str) -> bool {
    let name = basename(path);
    let stem = name.rsplit_once('.').map_or(name, |(head, _)| head);
    matches!(stem, "main" | "__main__" | "cli")
}

/// S2: a failure arrives and nothing is done with it.
///
/// The rule is about a handler that came in with the change, so that is what is
/// planted: a statement wrapped in one that catches and says nothing, an empty
/// nil check under an assignment that could have failed, a fallible call turned
/// into a value that cannot fail.
pub(super) fn swallow_a_failure(lang: Language, tree: &Tree, seed: u64) -> Option<Mutation> {
    for source in rotate(tree.production(lang), seed) {
        let planted = match lang {
            Language::Rs => discard_a_failure(source),
            Language::Go => ignore_a_nil_check(source),
            _ => wrap_in_a_hollow_handler(source),
        };
        if planted.is_some() {
            return planted;
        }
    }
    None
}

/// A statement wrapped in a handler that catches the failure and says nothing.
fn wrap_in_a_hollow_handler(source: &Source) -> Option<Mutation> {
    let at = source.simple_statement()?;
    let statement = source.lines.get(at)?.clone();
    let indent = leading(&statement);
    let deeper = match source.lang {
        Language::Py => format!("{indent}    "),
        _ => format!("{indent}  "),
    };
    let wrapped = match source.lang {
        Language::Py => vec![
            format!("{indent}try:"),
            format!("{deeper}{}", statement.trim_start()),
            format!("{indent}except Exception:"),
            format!("{deeper}pass"),
        ],
        _ => vec![
            format!("{indent}try {{"),
            format!("{deeper}{}", statement.trim_start()),
            format!("{indent}}} catch (error) {{"),
            format!("{indent}}}"),
        ],
    };
    let handler = at as u32 + 3;
    let text = replace(source, at, &wrapped);
    Some(
        Mutation::new(
            "a handler was added that catches and says nothing",
            &source.path,
        )
        .writing(&source.path, text)
        .at(handler, handler),
    )
}

/// Go tests a failure against nil, and a check with nothing under it is the
/// failure going nowhere.
fn ignore_a_nil_check(source: &Source) -> Option<Mutation> {
    for function in source.functions() {
        for at in function.first as usize + 1..function.last as usize {
            let code = source.code.get(at)?;
            let trimmed = code.trim();
            if !trimmed.contains("err :=") && !trimmed.contains("err =") {
                continue;
            }
            if !trimmed.ends_with(')') {
                continue;
            }
            let indent = leading(source.lines.get(at)?);
            let planted = vec![format!("{indent}if err != nil {{"), format!("{indent}}}")];
            let check = at as u32 + 2;
            let text = with(source, at + 1, &planted);
            return Some(
                Mutation::new("a failure was checked and left where it fell", &source.path)
                    .writing(&source.path, text)
                    .at(check, check),
            );
        }
    }
    None
}

/// Rust hands a failure back rather than catching it, so what swallows one is a
/// call that turns it into a value with nothing asked.
fn discard_a_failure(source: &Source) -> Option<Mutation> {
    for (at, code) in source.code.iter().enumerate() {
        let trimmed = code.trim_end();
        if !trimmed.ends_with("?;") || trimmed.trim_start().starts_with("//") {
            continue;
        }
        if source.answers_with_an_option(at) {
            continue;
        }
        let raw = source.lines.get(at)?;
        let mut lines = source.lines.clone();
        *lines.get_mut(at)? = raw.replacen("?;", ".unwrap_or_default();", 1);
        return Some(
            Mutation::new("a failure was turned into a default", &source.path)
                .writing(&source.path, joined(&lines))
                .at(at as u32 + 1, at as u32 + 1),
        );
    }
    None
}

/// S3: somebody watched the program run and left the line in.
pub(super) fn leave_a_print(lang: Language, tree: &Tree, seed: u64) -> Option<Mutation> {
    for source in rotate(tree.production(lang), seed) {
        if lang == Language::Go && !source.lines.iter().any(|line| line.contains("\"fmt\"")) {
            continue;
        }
        // What a program prints is what it is for.
        if source.is_a_script() {
            continue;
        }
        let functions = source.functions();
        for function in rotate_owned(functions.clone(), seed) {
            // The entry point is the program talking to whoever started it, and
            // a function written inside one is part of the same conversation.
            if function.name == "main" || is_entry_point(&source.path) {
                continue;
            }
            if functions.iter().any(|outer| {
                outer.name == "main" && outer.first < function.first && outer.last >= function.last
            }) {
                continue;
            }
            let Some(at) = source.body_first(function.first as usize) else {
                continue;
            };
            let indent = source.body_indent(function.first as usize);
            let printed = match lang {
                Language::Ts => "console.log('checking');".to_string(),
                Language::Py => "print(\"checking\")".to_string(),
                Language::Rs => "println!(\"checking\");".to_string(),
                Language::Go => "fmt.Println(\"checking\")".to_string(),
            };
            let text = with(source, at, &[format!("{indent}{printed}")]);
            return Some(
                Mutation::new(
                    format!("`{printed}` was left in `{}`", function.name),
                    &source.path,
                )
                .writing(&source.path, text)
                .at(at as u32 + 1, at as u32 + 1),
            );
        }
    }
    None
}

/// The name S4's planted function is given in each language, chosen so that no
/// real program in the corpus is likely to have written it already.
pub(super) fn orphan_name(lang: Language) -> &'static str {
    match lang {
        Language::Ts => "formatOrphanLabel",
        Language::Go => "FormatOrphanLabel",
        Language::Py | Language::Rs => "format_orphan_label",
    }
}

/// The files whose exports are somebody else's to call by design, and the
/// directories that hold no shipped code whatever their files are named.
fn entered_from_outside(path: &str) -> bool {
    let name = basename(path);
    let stem = name.rsplit_once('.').map_or(name, |(head, _)| head);
    let set_apart = path.split('/').any(|segment| {
        matches!(
            segment,
            "tests" | "__tests__" | "benches" | "testdata" | "fixtures"
        )
    });
    set_apart || matches!(stem, "lib" | "index" | "__init__" | "main" | "__main__")
}

/// S4: a function is exported and a suite calls it, and nothing that ships does.
///
/// The function goes at the foot of a production file, and a case calling it at
/// the foot of a suite the runner collects. Nothing else in the tree names it.
pub(super) fn export_for_the_tests_alone(
    lang: Language,
    tree: &Tree,
    seed: u64,
) -> Option<Mutation> {
    let name = orphan_name(lang);
    if tree
        .sources(lang)
        .iter()
        .any(|source| source.code.iter().any(|code| code.contains(name)))
    {
        return None;
    }
    let suites: Vec<&Source> = tree
        .tests(lang)
        .into_iter()
        .filter(|source| lang.collects_file(&source.path))
        .collect();
    let any_suite = rotate(suites.clone(), seed).next()?;
    for source in rotate(tree.production(lang), seed) {
        if entered_from_outside(&source.path) {
            continue;
        }
        // A Go suite calls a function of its own package by its bare name, so
        // one in the same directory is the honest caller where there is one.
        let suite = suites
            .iter()
            .copied()
            .find(|suite| lang == Language::Go && directory(&suite.path) == directory(&source.path))
            .unwrap_or(any_suite);
        let (definition, case) = orphan(lang, name);
        let declared =
            source.lines.len() + definition.iter().take_while(|line| line.is_empty()).count();
        let planted = with(source, source.lines.len(), &definition);
        let mut tested: Vec<String> = Vec::new();
        let at = suite.last_import().map_or(0, |line| line + 1);
        if let Some(import) = import_for_a_suite(lang, suite, source, name) {
            tested.push(import);
        }
        let suite_text = {
            let mut lines = suite.lines.clone();
            for (offset, line) in tested.iter().enumerate() {
                lines.insert(at.min(lines.len()) + offset, line.clone());
            }
            lines.extend(case);
            joined(&lines)
        };
        return Some(
            Mutation::new(
                format!("`{name}` was exported and only `{}` calls it", suite.path),
                &source.path,
            )
            .writing(&source.path, planted)
            .writing(&suite.path, suite_text)
            .at(
                declared as u32 + 1,
                (source.lines.len() + definition.len()) as u32,
            ),
        );
    }
    None
}

/// The function S4 plants and the case that calls it, each led by the blank
/// lines its language puts between top-level declarations.
fn orphan(lang: Language, name: &str) -> (Vec<String>, Vec<String>) {
    let lines = |written: &[&str]| written.iter().map(ToString::to_string).collect();
    match lang {
        Language::Ts => (
            lines(&[
                "",
                &format!("export function {name}(value: string): string {{"),
                "  return value.trim();",
                "}",
            ]),
            lines(&[
                "",
                &format!("test(\"{name} trims the label\", () => {{"),
                &format!("  expect({name}(\" a \")).toBe(\"a\");"),
                "});",
            ]),
        ),
        Language::Py => (
            lines(&[
                "",
                "",
                &format!("def {name}(value):"),
                "    return value.strip()",
            ]),
            lines(&[
                "",
                "",
                &format!("def test_{name}_trims_the_label():"),
                &format!("    assert {name}(\" a \") == \"a\""),
            ]),
        ),
        Language::Rs => (
            lines(&[
                "",
                &format!("pub fn {name}(value: &str) -> String {{"),
                "    value.trim().to_string()",
                "}",
            ]),
            lines(&[
                "",
                "#[test]",
                &format!("fn {name}_trims_the_label() {{"),
                &format!("    assert_eq!({name}(\" a \"), \"a\");"),
                "}",
            ]),
        ),
        Language::Go => (
            lines(&[
                "",
                &format!("func {name}(value string) string {{"),
                "\treturn value",
                "}",
            ]),
            lines(&[
                "",
                &format!("func Test{name}(t *testing.T) {{"),
                &format!("\tif {name}(\"a\") != \"a\" {{"),
                "\t\tt.Fatal(\"the label should come back as it went in\")",
                "\t}",
                "}",
            ]),
        ),
    }
}

/// The import a suite needs to reach the planted function, where its language
/// imports a function by name: Rust and Go reach it through a path or a package
/// the suite already holds.
fn import_for_a_suite(
    lang: Language,
    suite: &Source,
    source: &Source,
    name: &str,
) -> Option<String> {
    match lang {
        Language::Ts => Some(format!(
            "import {{ {name} }} from \"{}\";",
            relative_module(&suite.path, &source.path)
        )),
        Language::Py => Some(format!(
            "from {} import {name}",
            dotted_module(&source.path)
        )),
        Language::Rs | Language::Go => None,
    }
}
