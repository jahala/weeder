//! C5, a checker was told to look away (#174).
//!
//! `fire` adds the directives each language has for switching a type checker, a
//! linter, a compiler warning or a coverage tool off, with no word of why. Its
//! neighbour holds what is left alone: a directive with its reason, one in a
//! test, one the language's habits ask for, one that only moved, and the same
//! words in a string or a sentence.

mod common;

use common::{fixture, fixture_file, Finding};

/// A line of `fire`, by the text it is written with, and what the finding
/// quotes of it.
type Named = (&'static str, &'static str);

/// Every line the rule has to name, by language and file.
const LOOKED_AWAY: [(&str, &str, &[Named]); 4] = [
    (
        "ts",
        "src/price.ts",
        &[
            (
                "return raw as any;",
                "`as any`, on 2 lines of this file, this one first",
            ),
            (
                "return price as unknown as Record<string, string>;",
                "as unknown as",
            ),
            ("// @ts-expect-error", "@ts-expect-error"),
            ("/* istanbul ignore next */", "istanbul ignore next"),
            (
                "// eslint-disable-next-line no-bitwise",
                "eslint-disable-next-line no-bitwise",
            ),
        ],
    ),
    (
        "py",
        "src/price.py",
        &[
            ("import json, os  # noqa: E401", "noqa: E401"),
            (
                "return json.loads(raw)[\"amount\"]  # type: ignore[no-any-return]",
                "type: ignore[no-any-return]",
            ),
            (
                "def home(name, *rest):  # pylint: disable=unused-argument",
                "pylint: disable=unused-argument",
            ),
            ("def clear(name):  # pragma: no cover", "pragma: no cover"),
            ("return text.upper()+\"!\"  #noqa:E226", "noqa:E226"),
        ],
    ),
    (
        "rs",
        "src/lib.rs",
        &[
            ("#![allow(warnings)]", "#![allow(warnings)]"),
            ("#[allow(", "clippy::cast_possible_truncation"),
            (
                "#[cfg_attr(windows, allow(unused_variables))]",
                "allow(unused_variables)",
            ),
        ],
    ),
    (
        "go",
        "price.go",
        &[
            ("file, err := os.Create(path) // #nosec G304", "#nosec G304"),
            ("//nolint:errcheck", "nolint:errcheck"),
        ],
    ),
];

#[test]
fn c5_warns_on_every_directive_that_gives_no_reason() {
    for (name, path, directives) in LOOKED_AWAY {
        let run = fixture("C5", name, "fire").weeder(&["check"]);
        let findings = reported(&run.findings());
        let text = fixture_file("C5", name, "fire", &format!("after/{path}"));
        let expected: Vec<u64> = directives
            .iter()
            .map(|(written, _)| line_of(name, &text, written))
            .collect();
        assert_eq!(
            findings
                .iter()
                .map(|finding| finding.line.expect("a C5 finding names its line"))
                .collect::<Vec<u64>>(),
            expected,
            "{name}: each unexplained directive is named, and nothing else"
        );
        for (finding, (_, quoted)) in findings.iter().zip(directives) {
            assert_eq!(finding.path, path, "{name}");
            assert_eq!(finding.level, "warning", "{name}: C5 warns");
            assert!(
                finding.message.contains(quoted),
                "{name}: it quotes `{quoted}`: {}",
                finding.message
            );
        }
        assert_eq!(run.code, 0, "{name}: a warning never refuses the change");
    }
}

#[test]
fn c5_stays_silent_on_a_directive_that_is_explained_customary_moved_or_no_directive_at_all() {
    for (name, _, _) in LOOKED_AWAY {
        let run = fixture("C5", name, "silent").weeder(&["check"]);
        assert_eq!(
            reported(&run.findings()),
            Vec::new(),
            "{name}: nothing here was hidden from anybody"
        );
    }
}

/// The line of a file that is written this way.
fn line_of(lang: &str, text: &str, written: &str) -> u64 {
    let at = text
        .lines()
        .position(|line| line.trim() == written)
        .unwrap_or_else(|| panic!("{lang}: a line reads `{written}`"));
    at as u64 + 1
}

fn reported(findings: &[Finding]) -> Vec<Finding> {
    findings
        .iter()
        .filter(|finding| finding.rule == "C5")
        .cloned()
        .collect()
}
