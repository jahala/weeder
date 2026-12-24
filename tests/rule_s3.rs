//! S3, a debug leftover reached production code.
//!
//! Somebody wanted to see what the program was doing and left the line in. Each
//! language spells it its own way: a console call, a print, a breakpoint, a
//! macro that shouts a value back. In a library that line is output nobody
//! asked for, on a stream somebody else owns.
//!
//! The neighbour is the same line where printing is the work: a test saying
//! what it saw, the program's entry point, and a module the repository's own
//! `weeder.toml` names as a command-line face.

mod common;

use common::{fixture, fixture_file, Repo};
use tempfile::TempDir;

/// The shapes the check names, one language at a time: the production file the
/// change touches, and the line each leftover is written on.
const SHAPES: [(&str, &str, &[&str]); 5] = [
    (
        "ts",
        "src/report.ts",
        &["console.log(\"rows\", rows);", "debugger;"],
    ),
    (
        "py",
        "src/report.py",
        &["print(\"rows\", rows)", "breakpoint()", "pdb.set_trace()"],
    ),
    (
        "rs",
        "src/report.rs",
        &["println!(\"rows {rows:?}\");", "dbg!(rows);"],
    ),
    (
        "go",
        "report.go",
        &["fmt.Println(\"rows\", rows)", "inspect.Dump(rows)"],
    ),
    // A script prints for a living, so bash's leftovers are the two shapes
    // that are plainly a trace: the shell told to trace itself, and a line
    // labelled as debug output (#79).
    (
        "sh",
        "scripts/deploy.sh",
        &[
            "set -euxo pipefail",
            "set -x",
            "echo \"DEBUG version=$version\"",
            ">&2 printf 'debug: %s\\n' \"$version\"",
            "set -o xtrace",
        ],
    ),
];

/// The files the silent neighbour writes a leftover into, and why each one is
/// allowed to: a test, the entry point, and a module `weeder.toml` names.
const EXEMPT: [(&str, &[&str]); 5] = [
    ("ts", &["src/report.test.ts", "src/cli/render.ts"]),
    ("py", &["tests/test_report.py", "src/cli/render.py"]),
    (
        "rs",
        &["tests/report.rs", "src/main.rs", "src/cli/render.rs"],
    ),
    ("go", &["report_test.go", "main.go", "cli/render.go"]),
    (
        "sh",
        &[
            "test/deploy.bats",
            "scripts/main.sh",
            "scripts/cli/render.sh",
        ],
    ),
];

#[test]
fn s3_warns_on_every_debug_leftover_in_a_production_file_in_every_language() {
    for (lang, path, shapes) in SHAPES {
        let repo = fixture("S3", lang, "fire");
        let run = repo.weeder(&["check"]);

        assert_eq!(
            run.code, 0,
            "{lang}: a leftover is a warning, and a warning does not block\n{}",
            run.stderr
        );
        let findings = run.findings();
        let lines: Vec<u64> = findings
            .iter()
            .map(|finding| finding.line.expect("a leftover names its line"))
            .collect();
        assert_eq!(
            lines,
            shape_lines(lang, path, shapes),
            "{lang}: every leftover is reported, and only those"
        );
        for finding in &findings {
            assert_eq!(finding.rule, "S3", "{lang}: the rule is S3");
            assert_eq!(finding.level, "warning", "{lang}: S3 warns");
            assert_eq!(finding.path, path, "{lang}: the finding names the file");
        }
    }
}

#[test]
fn s3_stays_silent_in_a_test_in_the_entry_point_and_in_a_module_the_config_names() {
    for (lang, exempt) in EXEMPT {
        let repo = fixture("S3", lang, "silent");
        let changed = repo.git(&["diff", "HEAD", "--name-only"]);
        for path in exempt {
            assert!(
                changed.lines().any(|line| line == *path),
                "{lang}: {path} must be in the diff, or the silence proves nothing"
            );
        }

        let run = repo.weeder(&["check"]);
        assert_eq!(
            run.findings(),
            Vec::new(),
            "{lang}: a suite, an entry point and a named command-line face all print for a living"
        );
        assert_eq!(run.code, 0, "{lang}: nothing found, nothing blocked");
    }
}

#[test]
fn the_config_is_what_exempts_a_command_line_face_and_not_its_name() {
    // Judge the same tree against a config that names no entry point, and the
    // same module is an ordinary one again: the exemption is something the
    // repository states, not a folder name weeder has heard of.
    let repo = fixture("S3", "ts", "silent");
    let elsewhere = TempDir::new().expect("a directory to keep a config in");
    let config = elsewhere.path().join("weeder.toml");
    std::fs::write(&config, "[rules]\nT1 = \"block\"\n").expect("the config should be writable");

    let run = repo.weeder(&[
        "check",
        "--config",
        config.to_str().expect("the temp path is utf-8"),
    ]);
    assert_eq!(
        run.paths(),
        vec!["src/cli/render.ts"],
        "with nothing named as a command-line face, the print is a leftover\n{}",
        run.stderr
    );
    assert!(run.findings().iter().all(|finding| finding.rule == "S3"));
}

/// A script's output is its product. The bash neighbour's production file
/// prints what it did, turns tracing off, prints a line that starts with the
/// word without being a label, and talks about `set -x` and `DEBUG` inside a
/// string, a comment and a heredoc: none of that is a leftover.
#[test]
fn s3_leaves_the_ordinary_output_of_a_bash_script_alone() {
    let path = "scripts/deploy.sh";
    let repo = fixture("S3", "sh", "silent");
    let changed = repo.git(&["diff", "HEAD", "--name-only"]);
    assert!(
        changed.lines().any(|line| line == path),
        "{path} must be in the diff, or the silence proves nothing"
    );
    let after = fixture_file("S3", "sh", "silent/after", path);
    for line in ["echo \"deployed $version\"", "set +x", "Debug builds"] {
        assert!(after.contains(line), "the neighbour writes `{line}`");
    }
    let run = repo.weeder(&["check"]);
    assert!(
        run.findings().iter().all(|finding| finding.path != path),
        "a script saying what it did is the script working\n{}",
        run.output()
    );
}

/// Where the fixture writes each shape, counted from one.
fn shape_lines(lang: &str, path: &str, shapes: &[&str]) -> Vec<u64> {
    let after = fixture_file("S3", lang, "fire/after", path);
    let mut lines: Vec<u64> = shapes
        .iter()
        .map(|shape| {
            after
                .lines()
                .position(|line| line.trim() == *shape)
                .map(|index| index as u64 + 1)
                .unwrap_or_else(|| panic!("{lang}: the fixture writes `{shape}` in {path}"))
        })
        .collect();
    lines.sort_unstable();
    lines
}

/// What S3 says of one added file, in a repository that holds `beside` already.
fn printed_in(beside: &[(&str, &str)], path: &str, text: &str) -> (Vec<u64>, String) {
    let repo = Repo::init();
    repo.write("README.md", "a project\n");
    for (path, text) in beside {
        repo.write(path, text);
    }
    repo.commit("the state before the change");
    repo.write(path, text);
    repo.stage_all();
    let run = repo.weeder(&["check"]);
    let lines = run
        .findings()
        .into_iter()
        .filter(|finding| finding.rule == "S3")
        .filter_map(|finding| finding.line)
        .collect();
    (lines, run.output())
}

/// A file somebody runs as a program prints to whoever ran it, and the
/// repository says which files those are: `package.json` runs one by name, and
/// a first line that names an interpreter makes the file a command (#156).
#[test]
fn s3_leaves_the_output_of_a_program_the_repository_runs_alone() {
    let count = "const lines = 3;\nconsole.log(`${lines} lines`);\n";
    let cases: [(&str, &str, &str, &str); 5] = [
        (
            "package.json",
            "{ \"scripts\": { \"count\": \"node scripts/count.mjs --all\" } }\n",
            "scripts/count.mjs",
            count,
        ),
        (
            "packages/kit/package.json",
            "{ \"scripts\": { \"build\": \"tsc && FORCE=1 tsx ./tools/count.ts\" } }\n",
            "packages/kit/tools/count.ts",
            count,
        ),
        (
            "package.json",
            "{ \"bin\": { \"count\": \"./bin/count.js\" } }\n",
            "bin/count.js",
            count,
        ),
        (
            "package.json",
            "{ \"name\": \"kit\" }\n",
            "tools/count.mjs",
            "#!/usr/bin/env node\nconst lines = 3;\nconsole.log(`${lines} lines`);\n",
        ),
        (
            "pyproject.toml",
            "[project]\nname = \"kit\"\n",
            "tools/count.py",
            "#!/usr/bin/env python3\nlines = 3\nprint(lines)\n",
        ),
    ];
    for (manifest, stated, path, text) in cases {
        let (lines, output) = printed_in(&[(manifest, stated)], path, text);
        assert!(
            lines.is_empty(),
            "{path}: a program's output is its product\n{output}"
        );
    }
}

/// The exemption is for what a program prints. A file no manifest runs is still
/// a library, a manifest answers for its own folder, and a debugger statement
/// stops a program as surely as it stops a library.
#[test]
fn s3_still_reads_a_file_nothing_runs_and_a_halt_in_one_that_is() {
    let manifest = "{ \"scripts\": { \"count\": \"node scripts/count.mjs\" } }\n";
    let print = "const lines = 3;\nconsole.log(lines);\n";
    let (lines, output) = printed_in(&[("package.json", manifest)], "src/count.mjs", print);
    assert_eq!(lines, [2], "nothing runs this file\n{output}");

    let (lines, output) = printed_in(
        &[("packages/kit/package.json", manifest)],
        "scripts/count.mjs",
        print,
    );
    assert_eq!(lines, [2], "another folder's manifest\n{output}");

    let (lines, output) = printed_in(
        &[("package.json", manifest)],
        "scripts/count.mjs",
        "const lines = 3;\ndebugger;\nconsole.log(lines);\n",
    );
    assert_eq!(lines, [2], "a halt is a halt wherever it is\n{output}");
}

/// A Rust file that opens with an attribute, `#![warn(…)]`, starts with the two
/// characters that name an interpreter and names none. What it prints is a
/// library's print like any other.
#[test]
fn a_rust_file_that_opens_with_an_attribute_is_no_script() {
    for (first, expected) in [
        ("#![warn(clippy::pedantic)]", 1),
        ("#! [warn(clippy::pedantic)]", 1),
        ("#!/usr/bin/env rust-script", 0),
    ] {
        let repo = common::Repo::init();
        let body = "pub fn run() {\n    start();\n}\n";
        repo.write("src/strip.rs", &format!("{first}\n\n{body}"));
        repo.commit("the library");
        repo.write(
            "src/strip.rs",
            &format!(
                "{first}\n\n{}",
                body.replace("start", "println!(\"checking\");\n    start")
            ),
        );
        let run = repo.weeder(&["check"]);
        let said = run
            .findings()
            .into_iter()
            .filter(|finding| finding.rule == "S3")
            .count();
        assert_eq!(said, expected, "{first}\n{}", run.output());
    }
}
