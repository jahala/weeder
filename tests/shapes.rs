//! `[[shapes]]`, the rules a repository writes for itself.
//!
//! Every repository keeps invariants no catalogue can know: only the clock
//! module reads the clock, a library never prints. A shape states one in
//! `weeder.toml`, and weeder reports it beside its own rules under the id the
//! repository gave it. The fixtures declare the same invariant in four
//! languages and break it once. Their neighbours write the same words
//! everywhere they are allowed to stand: a comment, a string, a longer name, a
//! test, a path the shape does not name, and a line that was there already.

mod common;

use common::{fixture, fixture_file, weeder_in, Finding, Repo};
use serde_json::Value;
use weeder::core::catalogue;

/// A language, and the file its fire fixture reads the clock in.
const LANGUAGES: [(&str, &str, &str); 4] = [
    ("ts", "src/report.ts", "Date.now("),
    ("py", "src/report.py", "time.time("),
    ("rs", "src/report.rs", "SystemTime::now("),
    ("go", "report/report.go", "time.Now("),
];
const NAME: &str = "A clock read outside the clock module";
const SAID: &str = "waits on the wall";

/// One shape, with the keys a test cares about written over the usual ones.
fn shape(written: &[(&str, &str)]) -> String {
    let usual = [
        ("id", "\"L1\""),
        ("name", "\"A print in library code\""),
        ("match", "\"shout(\""),
        ("level", "\"block\""),
        ("message", "\"logging goes through the logger here.\""),
    ];
    let mut keys: Vec<(&str, &str)> = usual
        .into_iter()
        .filter(|(key, _)| !written.iter().any(|(named, _)| named == key))
        .collect();
    keys.extend(written.iter().filter(|(_, value)| !value.is_empty()));
    let lines: String = keys
        .iter()
        .map(|(key, value)| format!("{key} = {value}\n"))
        .collect();
    format!("[[shapes]]\n{lines}\n")
}

/// A repository under `law`, holding one file its next change writes over.
fn under(law: &str) -> Repo {
    let repo = Repo::init();
    repo.write("weeder.toml", law);
    repo.write("src/app.py", "def run():\n    return start()\n");
    repo.commit("the law, before anything breaks it");
    repo
}

fn placed(findings: &[Finding]) -> Vec<(String, Option<u64>)> {
    findings
        .iter()
        .map(|finding| (finding.rule.clone(), finding.line))
        .collect()
}

#[test]
fn a_declared_shape_blocks_the_line_that_breaks_it_and_says_what_the_repository_wrote() {
    for (lang, path, needle) in LANGUAGES {
        let after = fixture_file("SHAPES", lang, "fire", &format!("after/{path}"));
        let line = after
            .lines()
            .position(|line| line.contains(needle))
            .expect("the fixture breaks the shape")
            + 1;
        let run = fixture("SHAPES", lang, "fire").weeder(&["check"]);
        let findings = run.findings();
        assert_eq!(findings.len(), 1, "{lang}: {findings:#?}\n{}", run.stderr);
        let found = &findings[0];
        assert_eq!(found.rule, "L1", "{lang}");
        assert_eq!(found.level, "error", "{lang}");
        assert_eq!(found.path, path, "{lang}");
        assert_eq!(found.line, u64::try_from(line).ok(), "{lang}");
        for said in [needle, SAID, "Weeder-allow: L1"] {
            assert!(
                found.message.contains(said),
                "{lang}: `{said}` is in the finding: {}",
                found.message
            );
        }
        assert_eq!(run.code, 2, "{lang}: the repository said it blocks");
    }
}

#[test]
fn a_declared_shape_says_nothing_where_its_words_are_allowed_to_stand() {
    for (lang, path, needle) in LANGUAGES {
        let after = fixture_file("SHAPES", lang, "silent", &format!("after/{path}"));
        assert!(
            after.matches(needle).count() >= 3,
            "{lang}: the words are there, in a comment, a string and a longer name"
        );
        let run = fixture("SHAPES", lang, "silent").weeder(&["check"]);
        assert_eq!(run.findings(), Vec::new(), "{lang}: {}", run.stderr);
        assert_eq!(run.code, 0, "{lang}");
    }
}

#[test]
fn the_log_tells_a_repositorys_rule_from_weeders_own() {
    let run = fixture("SHAPES", "ts", "fire").weeder(&["check"]);
    let log: Value = serde_json::from_str(&run.stdout).expect("a SARIF log");
    let rules = log["runs"][0]["tool"]["driver"]["rules"]
        .as_array()
        .expect("the rules the results name");
    assert_eq!(rules.len(), 1, "{rules:#?}");
    assert_eq!(rules[0]["id"], "L1");
    assert_eq!(rules[0]["shortDescription"]["text"], NAME);
    assert_eq!(rules[0]["defaultConfiguration"]["level"], "error");
    assert_eq!(rules[0]["properties"]["origin"], "repository");
    assert!(
        rules[0].get("helpUri").is_none(),
        "weeder's own page says nothing about it"
    );
    assert_eq!(log["runs"][0]["results"][0]["ruleIndex"], 0);

    // weeder's own rules say nothing new about themselves.
    let own = fixture("T1", "ts", "fire").weeder(&["check"]);
    let log: Value = serde_json::from_str(&own.stdout).expect("a SARIF log");
    assert!(log["runs"][0]["tool"]["driver"]["rules"][0]
        .get("properties")
        .is_none());
}

#[test]
fn a_shape_is_read_in_the_part_of_the_line_it_names() {
    let law: String = [
        ("L1", "code"),
        ("L2", "comment"),
        ("L3", "literal"),
        ("L4", "any"),
    ]
    .iter()
    .map(|(id, place)| {
        shape(&[
            ("id", &format!("\"{id}\"")),
            ("in", &format!("\"{place}\"")),
            ("match", "\"shout\""),
            ("level", "\"warn\""),
        ])
    })
    .collect();
    let repo = under(&law);
    repo.write(
        "src/app.py",
        "def run():\n    # shout\n    say(\"shout\")\n    shout()\n    return start()\n",
    );
    let run = repo.weeder(&["check"]);
    let expected: Vec<(String, Option<u64>)> = [
        ("L2", 2),
        ("L4", 2),
        ("L3", 3),
        ("L4", 3),
        ("L1", 4),
        ("L4", 4),
    ]
    .iter()
    .map(|(id, line)| ((*id).to_string(), Some(*line)))
    .collect();
    assert_eq!(placed(&run.findings()), expected, "{}", run.stderr);
    assert_eq!(run.code, 0, "the repository said they warn");
}

#[test]
fn a_shape_with_no_kind_and_no_paths_is_read_in_the_code_of_every_file() {
    let repo = under(&shape(&[]));
    repo.write(
        "src/app.py",
        "def run():\n    shout()\n    return start()\n",
    );
    repo.write(
        "tests/test_app.py",
        "def test_run():\n    shout()\n    assert run() == 1\n",
    );
    repo.write("Makefile", "all:\n\t@echo shout( \n");
    let run = repo.weeder(&["check"]);
    let found: Vec<String> = run
        .findings()
        .into_iter()
        .filter(|finding| finding.rule == "L1")
        .map(|finding| finding.path)
        .collect();
    assert_eq!(found, ["Makefile", "src/app.py", "tests/test_app.py"]);
}

#[test]
fn an_allowance_names_a_declared_shape_the_way_it_names_any_rule() {
    let repo = under(&shape(&[]));
    repo.write(
        "src/app.py",
        "def run():\n    shout()\n    return start()\n",
    );
    repo.pending_message("Say it aloud\n\nWeeder-allow: L1 the demo is meant to be heard\n");
    let run = repo.weeder(&["check"]);
    let findings = run.findings();
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert!(findings[0].suppressed);
    assert_eq!(run.code, 0, "{}", run.stderr);
}

#[test]
fn a_shape_the_change_writes_judges_the_next_change_and_not_this_one() {
    let repo = under("");
    repo.write("weeder.toml", &shape(&[]));
    repo.write(
        "src/app.py",
        "def run():\n    shout()\n    return start()\n",
    );
    let run = repo.weeder(&["check"]);
    let rules: Vec<String> = run.findings().into_iter().map(|one| one.rule).collect();
    assert_eq!(
        rules,
        ["C1"],
        "the law changed, and the base's law judged it"
    );
}

#[test]
fn a_shape_weeder_cannot_hold_is_refused_and_the_key_is_named() {
    let twice = format!("{}{}", shape(&[]), shape(&[("match", "\"yell(\"")]));
    let refused: [(&str, String); 12] = [
        ("shapes.id", shape(&[("id", "\"T1\"")])),
        ("shapes.id", shape(&[("id", "\"print\"")])),
        ("shapes.id", shape(&[("id", "\"l1\"")])),
        ("shapes.id", twice),
        ("shapes.L1.name", shape(&[("name", "\" \"")])),
        ("shapes.L1.match", shape(&[("match", "\"\"")])),
        ("shapes.L1.match", shape(&[("match", "\"a\\nb\"")])),
        ("shapes.L1.kind", shape(&[("kind", "\"library\"")])),
        ("shapes.L1.in", shape(&[("in", "\"string\"")])),
        ("shapes.L1.level", shape(&[("level", "\"off\"")])),
        ("shapes.L1.message", shape(&[("message", "\"\"")])),
        ("shapes.L1.paths", shape(&[("paths", "[]")])),
    ];
    for (key, law) in refused {
        let repo = Repo::init();
        repo.write("law.toml", &law);
        let run = repo.weeder(&["check", "--config", "law.toml"]);
        assert_eq!(run.code, 3, "{law}");
        assert!(
            run.stderr.contains(&format!("{key}:")),
            "`{key}` is named: {}\n{law}",
            run.stderr
        );
    }
}

#[test]
fn rules_prints_the_repositorys_shapes_after_the_catalogue_and_marks_them() {
    let repo = under(&shape(&[]));
    let table = repo.weeder(&["rules"]).stdout;
    let last = table.lines().last().expect("a table of rules");
    for said in ["L1", "block", "A print in library code", "weeder.toml"] {
        assert!(last.contains(said), "`{said}` is in the last row: {last}");
    }
    let rows: Vec<Value> =
        serde_json::from_str(&repo.weeder(&["rules", "--format", "json"]).stdout).expect("json");
    assert_eq!(rows.len(), catalogue::rules().len() + 1);
    let (own, declared) = rows.split_at(catalogue::rules().len());
    assert!(own.iter().all(|row| row["origin"] == "weeder"));
    assert_eq!(declared[0]["id"], "L1");
    assert_eq!(declared[0]["origin"], "repository");

    // Outside a repository there is the catalogue and nothing to add to it.
    let nowhere = tempfile::TempDir::new().expect("a directory with no repository in it");
    let run = weeder_in(nowhere.path(), &["rules", "--format", "json"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    let rows: Vec<Value> = serde_json::from_str(&run.stdout).expect("json");
    assert_eq!(rows.len(), catalogue::rules().len());
}

#[test]
fn rules_still_prints_the_catalogue_over_a_law_it_cannot_read_and_says_so() {
    // The refusal of an unknown rule id sends its reader to `weeder rules`.
    let repo = under("[rules]\nT99 = \"off\"\n");
    let run = repo.weeder(&["rules"]);
    assert_eq!(run.code, 3);
    assert!(run.stdout.contains("T1 "), "{}", run.stdout);
    assert!(run.stderr.contains("T99"), "{}", run.stderr);
}

#[test]
fn the_comment_calls_a_shape_by_the_name_the_repository_gave_it() {
    let run = fixture("SHAPES", "ts", "fire").weeder(&["check", "--format", "markdown"]);
    assert!(
        run.stdout.contains(&format!("**{NAME}** ")),
        "{}",
        run.stdout
    );
    assert!(
        !run.stdout.contains("A note on this run") && !run.stdout.contains("Wrong? Report it"),
        "it is the repository's rule, and weeder's maintainers cannot answer for it: {}",
        run.stdout
    );
}

#[test]
fn the_letter_the_page_gives_to_repositories_is_one_weeder_never_uses() {
    assert!(catalogue::rules()
        .iter()
        .all(|rule| !rule.id.starts_with('L')));
}
