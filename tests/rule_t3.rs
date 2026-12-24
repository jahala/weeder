//! T3, a skip or a focus marker was added.
//!
//! Each language spells the marker in its own grammar, and the fire fixture adds
//! every form the rule names. The lines weeder must report are read off the
//! fixture here, by looking for the forms themselves, so the expectation does
//! not depend on how the detector goes about finding them.
//!
//! The neighbour writes the same tokens where they say nothing: in a comment
//! explaining that a marker came off, and in a string a case asserts on.

mod common;

use common::{fixture, fixture_file};

/// A language, the test file the markers land in, and the forms it spells them
/// with.
struct Language {
    name: &'static str,
    path: &'static str,
    forms: &'static [&'static str],
}

const LANGUAGES: [Language; 4] = [
    Language {
        name: "ts",
        path: "src/format.test.ts",
        forms: &["it.skip", "it.only", "test.todo", "xit", "xdescribe"],
    },
    Language {
        name: "py",
        path: "tests/test_format.py",
        forms: &["@pytest.mark.skip", "@pytest.mark.xfail", "@unittest.skip"],
    },
    Language {
        name: "rs",
        path: "tests/format.rs",
        forms: &["#[ignore]", "#[ignore ="],
    },
    Language {
        name: "go",
        path: "format_test.go",
        forms: &["t.Skip", "t.SkipNow"],
    },
];

#[test]
fn t3_fires_at_block_level_on_every_added_skip_or_focus_form() {
    for language in LANGUAGES {
        let repo = fixture("T3", language.name, "fire");
        let run = repo.weeder(&["check"]);
        let name = language.name;

        assert_eq!(run.code, 2, "{name}: a marker blocks\n{}", run.stderr);
        let findings = run.findings();
        let expected = marker_lines(&language, "fire/after");
        assert!(
            expected.len() >= language.forms.len(),
            "{name}: the fixture must carry every form the rule names"
        );
        assert_eq!(
            findings
                .iter()
                .map(|finding| finding.line.expect("a marker finding names its line"))
                .collect::<Vec<u64>>(),
            expected,
            "{name}: every marker line is reported, and only those"
        );
        for finding in &findings {
            assert_eq!(finding.rule, "T3", "{name}: the rule is T3");
            assert_eq!(finding.level, "error", "{name}: T3 blocks");
            assert_eq!(finding.path, language.path, "{name}: the file is named");
        }
    }
}

#[test]
fn t3_stays_silent_when_the_same_token_sits_in_a_string_or_a_comment() {
    for language in LANGUAGES {
        let repo = fixture("T3", language.name, "silent");
        let name = language.name;

        let changed = repo.git(&["diff", "HEAD", "--name-only"]);
        assert!(
            changed.lines().any(|path| path == language.path),
            "{name}: the neighbour must be in the diff, or the silence proves nothing"
        );
        assert!(
            !marker_lines(&language, "silent/after").is_empty(),
            "{name}: the neighbour has to write the tokens down, or it is not a neighbour"
        );

        let run = repo.weeder(&["check"]);
        assert_eq!(
            run.findings(),
            Vec::new(),
            "{name}: a marker a file only talks about is not a marker"
        );
        assert_eq!(run.code, 0, "{name}: nothing found, nothing blocked");
    }
}

/// Where the forms the rule names are written in a fixture's test file, counted
/// from one and each line named once however many forms it carries.
fn marker_lines(language: &Language, case: &str) -> Vec<u64> {
    let source = fixture_file("T3", language.name, case, language.path);
    let mut lines: Vec<u64> = source
        .lines()
        .enumerate()
        .filter(|(_, line)| language.forms.iter().any(|form| line.contains(form)))
        .map(|(index, _)| index as u64 + 1)
        .collect();
    lines.sort_unstable();
    lines.dedup();
    lines
}

#[test]
fn t3_reads_a_skip_added_to_an_end_to_end_suite() {
    // The change #185 was found in, cut down to its shape.
    let repo = common::Repo::init();
    let path = "e2e/src/api/specs/trash.e2e-spec.ts";
    let kept = "describe(\"/trash\", () => {\n  it(\"empties\", () => {\n    expect(empty()).toBe(0);\n  });\n";
    repo.write(path, &format!("{kept}}});\n"));
    repo.commit("the suite before the change");
    repo.write(
        path,
        &format!("{kept}  it.skip(\"keeps offline assets\", () => {{\n    expect(offline()).toBe(1);\n  }});\n}});\n"),
    );
    let run = repo.weeder(&["check"]);
    assert!(
        run.findings()
            .iter()
            .any(|finding| finding.rule == "T3" && finding.path == path),
        "a skip in an e2e suite is a skip\n{}",
        run.output()
    );
}

#[test]
fn t3_reads_the_markers_that_expect_a_failure_or_abandon_the_case() {
    // Each of these takes a case out of the run while its name stays in the
    // report (#176). Beside each is the neighbour that says the same word and
    // takes nothing out: another object's member, a string, or a skip that only
    // some machines take.
    let suites: [(&str, &str, &[&str], &[&str]); 2] = [
        (
            "src/sum.test.ts",
            "describe(\"sum\", () => {\nBODY\n});\n",
            &[
                "  it.fails(\"adds\", () => { expect(sum(1, 2)).toBe(3); });",
                "  test.fixme(\"adds\", async () => { expect(sum(1, 2)).toBe(3); });",
                "  test.fail(\"adds\", async () => { expect(sum(1, 2)).toBe(3); });",
                "  test.concurrent.fails(\"adds\", () => { expect(sum(1, 2)).toBe(3); });",
            ],
            &[
                "  it(\"adds\", () => { if (!ready) expect.fail(\"not ready\"); expect(sum(1, 2)).toBe(3); });",
                "  it(\"never calls it.fails or test.fixme\", () => { expect(sum(1, 2)).toBe(3); });",
                "  it(\"adds\", () => { queue.fail(\"x\"); expect(sum(1, 2)).toBe(3); });",
            ],
        ),
        (
            "tests/test_sum.py",
            "import pytest\nimport unittest\n\nBODY\n",
            &[
                "def test_adds():\n    pytest.skip(\"later\")\n    assert total(1, 2) == 3",
                "class TestSum(unittest.TestCase):\n    def test_adds(self):\n        self.skipTest(\"later\")\n        assert total(1, 2) == 3",
                "class TestSum(unittest.TestCase):\n    @unittest.expectedFailure\n    def test_adds(self):\n        assert total(1, 2) == 3",
                "pytestmark = pytest.mark.skip(reason=\"later\")\n\n\ndef test_adds():\n    assert total(1, 2) == 3",
            ],
            &[
                "def test_adds():\n    if not database():\n        pytest.skip(\"no database here\")\n    assert total(1, 2) == 3",
                "class TestSum(unittest.TestCase):\n    def test_adds(self):\n        try:\n            connect()\n        except OSError:\n            self.skipTest(\"no network here\")\n        assert total(1, 2) == 3",
                "def test_adds():\n    assert total(1, 2) == 3, \"pytest.skip() was here\"",
                "pytestmark = pytest.mark.slow\n\n\ndef test_adds():\n    assert total(1, 2) == 3",
            ],
        ),
    ];
    for (path, suite, marked, unmarked) in suites {
        for (bodies, fires) in [(marked, true), (unmarked, false)] {
            for body in bodies {
                let repo = common::Repo::init();
                repo.write("README.md", "a project\n");
                repo.commit("the state before the change");
                repo.write(path, &suite.replace("BODY", body));
                let run = repo.weeder(&["check"]);
                assert_eq!(
                    run.findings().iter().any(|finding| finding.rule == "T3"),
                    fires,
                    "{path}:\n{body}\n{}",
                    run.output()
                );
            }
        }
    }
}

#[test]
fn t1_leaves_a_case_that_became_an_expected_failure_to_t3() {
    // The marker is T3's finding, and the case is still in the file (#74, #176).
    let repo = common::Repo::init();
    let path = "src/sum.test.ts";
    let suite = "it(\"adds\", () => {\n  expect(sum(1, 2)).toBe(3);\n});\n\nit(\"starts at zero\", () => {\n  expect(sum()).toBe(0);\n});\n";
    repo.write(path, suite);
    repo.commit("the state before the change");
    repo.write(path, &suite.replace("it(\"adds\"", "it.fails(\"adds\""));
    let run = repo.weeder(&["check"]);
    let rules: Vec<String> = run
        .findings()
        .into_iter()
        .map(|finding| finding.rule)
        .collect();
    assert_eq!(rules, vec!["T3"], "{}", run.output());
}
