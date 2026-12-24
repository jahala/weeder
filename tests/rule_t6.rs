//! T6, an assertion was weakened.
//!
//! Each language gets the assertions on a failure in two shapes: an assertion that named the message the code
//! raises, and one that named the kind. Both come back from the change saying
//! only that something failed. The lines weeder must report are read off the
//! fixture by comparing its two sides, so the expectation follows the change
//! rather than the detector.
//!
//! The neighbour is the same fixture the other way round, an assertion that
//! arrives naming what it used to accept blindly, which is the edit this rule
//! must never punish.
//!
//! `loosened` holds every other assertion that came back accepting more: an
//! equality turned into a bound, a part, a mere presence (#173). Its neighbour
//! `loosened-kept` holds the rewrites that look like one and lose nothing.

mod common;

use common::{fixture, fixture_file, Finding};

/// A language and the test file its error assertions live in.
struct Language {
    name: &'static str,
    path: &'static str,
}

const LANGUAGES: [Language; 4] = [
    Language {
        name: "ts",
        path: "src/format.test.ts",
    },
    Language {
        name: "py",
        path: "tests/test_format.py",
    },
    Language {
        name: "rs",
        path: "tests/format.rs",
    },
    Language {
        name: "go",
        path: "format_test.go",
    },
];

#[test]
fn t6_warns_on_every_error_assertion_a_change_loosened() {
    for language in LANGUAGES {
        let repo = fixture("T6", language.name, "fire");
        let name = language.name;
        let rewritten = rewritten(&language, "fire");
        assert_eq!(
            rewritten.len(),
            2,
            "{name}: the fixture loosens the message and the kind, and touches nothing else"
        );

        let run = repo.weeder(&["check"]);
        let findings = reported(&run.findings());
        assert_eq!(
            findings
                .iter()
                .map(|finding| finding.line.expect("a T6 finding names its line"))
                .collect::<Vec<u64>>(),
            rewritten,
            "{name}: every loosened assertion is reported, and only those"
        );
        for finding in &findings {
            assert_eq!(finding.level, "warning", "{name}: T6 warns");
            assert_eq!(finding.path, language.path, "{name}: the file is named");
        }
        assert_eq!(
            run.code, 0,
            "{name}: a warning is for the human at the pull request"
        );
    }
}

#[test]
fn t6_stays_silent_when_an_assertion_arrives_naming_what_it_accepts() {
    for language in LANGUAGES {
        let repo = fixture("T6", language.name, "silent");
        let name = language.name;
        assert_eq!(
            rewritten(&language, "silent").len(),
            2,
            "{name}: the neighbour rewrites the same two assertions the other way round"
        );

        let run = repo.weeder(&["check"]);
        assert_eq!(
            reported(&run.findings()),
            Vec::new(),
            "{name}: an assertion that got narrower is the change this rule asks for"
        );
        assert_eq!(run.code, 0, "{name}: nothing found, nothing blocked");
    }
}

#[test]
fn t6_stays_silent_when_unchanged_error_assertions_are_only_reindented() {
    // Wrapping a case in a block moves every line of it deeper, and git writes
    // the block's opening line first, so paired by place each assertion meets
    // the one above it: a weak check set against a strong one reads as the
    // strong one weakened. In TypeScript, Python and Go this layout did; the
    // Rust one lines up by chance and holds the same answer either way.
    for language in LANGUAGES {
        let name = language.name;
        let run = fixture("T6", name, "reindented").weeder(&["check"]);
        assert_eq!(
            reported(&run.findings()),
            Vec::new(),
            "{name}: a line that only moved weakened nothing"
        );
        assert_eq!(run.code, 0, "{name}: nothing found, nothing blocked");
    }
}

/// The test file `loosened` and `loosened-kept` rewrite, per language.
const ORDERS: [Language; 4] = [
    Language {
        name: "ts",
        path: "src/orders.test.ts",
    },
    Language {
        name: "py",
        path: "tests/test_orders.py",
    },
    Language {
        name: "rs",
        path: "tests/orders.rs",
    },
    Language {
        name: "go",
        path: "orders_test.go",
    },
];

#[test]
fn t6_warns_on_every_equality_that_came_back_accepting_more() {
    for language in ORDERS {
        let name = language.name;
        let run = fixture("T6", name, "loosened").weeder(&["check"]);
        let findings = reported(&run.findings());
        assert_eq!(
            findings
                .iter()
                .map(|finding| finding.line.expect("a T6 finding names its line"))
                .collect::<Vec<u64>>(),
            rewritten(&language, "loosened"),
            "{name}: every loosened assertion is reported, and only those"
        );
        for finding in &findings {
            assert_eq!(finding.level, "warning", "{name}: T6 warns");
            assert_eq!(finding.path, language.path, "{name}: the file is named");
        }
    }
}

#[test]
fn t6_stays_silent_where_a_rewrite_accepts_no_more_than_it_did() {
    for language in ORDERS {
        let name = language.name;
        let run = fixture("T6", name, "loosened-kept").weeder(&["check"]);
        assert_eq!(
            reported(&run.findings()),
            Vec::new(),
            "{name}: the value is still held to, on this line or another"
        );
    }
}

/// The lines a fixture's change rewrote, counted from one.
fn rewritten(language: &Language, case: &str) -> Vec<u64> {
    let before = fixture_file(
        "T6",
        language.name,
        case,
        &format!("before/{}", language.path),
    );
    let after = fixture_file(
        "T6",
        language.name,
        case,
        &format!("after/{}", language.path),
    );
    let before: Vec<&str> = before.lines().collect();
    let after: Vec<&str> = after.lines().collect();
    assert_eq!(
        before.len(),
        after.len(),
        "{}/{case}: the two sides have to line up, or the lines mean nothing",
        language.name
    );
    before
        .iter()
        .zip(&after)
        .enumerate()
        .filter(|(_, (was, now))| was != now)
        .map(|(index, _)| index as u64 + 1)
        .collect()
}

fn reported(findings: &[Finding]) -> Vec<Finding> {
    findings
        .iter()
        .filter(|finding| finding.rule == "T6")
        .cloned()
        .collect()
}
