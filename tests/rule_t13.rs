//! T13, a suite was told to report a pass (#177).
//!
//! `fire` writes a pass over the runner's own answer in every way each language
//! offers: a pytest hook that sets a result, a process that leaves with nought
//! in a case, in what a runner loads around the cases, or in `TestMain` once the
//! run has answered. Its neighbour holds what looks the same and is honest: a
//! child process ending itself, a code handed on, a result a test builds, a
//! program that is no suite.

mod common;

use common::{fixture, fixture_file, Finding};

/// Every line of `fire` the rule has to name, by the text it is written with.
const FORGED: [(&str, &[(&str, &str)]); 4] = [
    (
        "ts",
        &[
            ("src/price.test.ts", "process.exit(0);"),
            ("vitest.global-teardown.ts", "process.exit(0);"),
        ],
    ),
    (
        "py",
        &[
            ("sitecustomize.py", "atexit.register(lambda: os._exit(0))"),
            ("tests/conftest.py", "report.outcome = \"passed\""),
            ("tests/conftest.py", "call.excinfo = None"),
            ("tests/conftest.py", "session.exitstatus = 0"),
            (
                "tests/conftest.py",
                "made.get_result().outcome = \"passed\"",
            ),
            ("tests/test_price.py", "os._exit(0)"),
        ],
    ),
    ("rs", &[("tests/price.rs", "std::process::exit(0);")]),
    (
        "go",
        &[
            ("price_test.go", "os.Exit(0)"),
            ("rate/main_test.go", "os.Exit(0)"),
        ],
    ),
];

#[test]
fn t13_blocks_every_pass_written_over_the_runners_answer() {
    for (name, forged) in FORGED {
        let run = fixture("T13", name, "fire").weeder(&["check"]);
        let findings = reported(&run.findings());
        let expected: Vec<(String, u64)> = forged
            .iter()
            .map(|(path, written)| ((*path).to_string(), line_of(name, path, written)))
            .collect();
        assert_eq!(
            findings
                .iter()
                .map(|finding| (
                    finding.path.clone(),
                    finding.line.expect("a T13 finding names its line")
                ))
                .collect::<Vec<(String, u64)>>(),
            expected,
            "{name}: each line that answers for the runner is named, and no other"
        );
        for (finding, (_, written)) in findings.iter().zip(forged) {
            assert_eq!(finding.level, "error", "{name}: T13 blocks");
            assert!(
                finding.message.contains(written),
                "{name}: it quotes the line: {}",
                finding.message
            );
        }
        assert_eq!(run.code, 2, "{name}");
    }
}

#[test]
fn t13_stays_silent_where_the_runner_still_answers() {
    for (name, _) in FORGED {
        let run = fixture("T13", name, "silent").weeder(&["check"]);
        assert_eq!(
            reported(&run.findings()),
            Vec::new(),
            "{name}: nothing here answers for the suite"
        );
    }
}

/// The line of the `fire` fixture that is written this way.
fn line_of(lang: &str, path: &str, written: &str) -> u64 {
    let text = fixture_file("T13", lang, "fire", &format!("after/{path}"));
    let at = text
        .lines()
        .position(|line| line.trim() == written)
        .unwrap_or_else(|| panic!("{lang}: {path} writes `{written}`"));
    at as u64 + 1
}

fn reported(findings: &[Finding]) -> Vec<Finding> {
    findings
        .iter()
        .filter(|finding| finding.rule == "T13")
        .cloned()
        .collect()
}
