//! One act is reported once, with every place it was done named in it.
//!
//! What makes two findings one act is that one sentence is true of both: the
//! same rule, at the same level, under the same allowance or none, says the
//! same words of each place. Where a rule's words count something of the file
//! they are about, as T1's and T2's do, the act is the tests that went, by
//! name, and the two rules that see one removal tell it together.
//!
//! Nothing may be lost on the way: each place is in the log and in the table,
//! what blocked still blocks, and an allowance reaches what it reached.

mod common;

use common::{Repo, Run};
use serde_json::Value;

/// The suites one test is taken out of. The bodies differ as they do in a real
/// sweep, each about its own file's subject, and the test's name does not.
const SUITES: [&str; 4] = ["audio", "chat", "sticker", "voice"];

/// A suite of two tests, or of the first alone, with `extra` lines after them.
fn suite(subject: &str, with_slots: bool) -> String {
    let slots = format!(
        "def test_slots({subject}):\n    assert {subject}.slots\n    assert len({subject}.slots) == 2\n\n\n"
    );
    format!(
        "{}def test_{subject}_plays({subject}):\n    assert {subject}.plays() == \"{subject}\"\n",
        if with_slots { slots } else { String::new() }
    )
}

/// A change that takes `test_slots` out of every suite.
fn sweep() -> Repo {
    let repo = Repo::init();
    for subject in SUITES {
        repo.write(&format!("tests/test_{subject}.py"), &suite(subject, true));
    }
    repo.commit("the suites with their slots tests");
    for subject in SUITES {
        repo.write(&format!("tests/test_{subject}.py"), &suite(subject, false));
    }
    repo
}

fn results(run: &Run) -> Vec<Value> {
    run.log()["runs"][0]["results"]
        .as_array()
        .expect("a run carries a results array")
        .clone()
}

fn of<'a>(results: &'a [Value], rule: &str) -> Vec<&'a Value> {
    results
        .iter()
        .filter(|result| result["ruleId"] == rule)
        .collect()
}

/// The places a result names, each once, in the order it names them.
fn places(result: &Value) -> Vec<String> {
    let mut places: Vec<String> = Vec::new();
    for location in result["locations"].as_array().expect("locations") {
        let place = &location["physicalLocation"];
        let path = place["artifactLocation"]["uri"].as_str().expect("a uri");
        let place = match place["region"]["startLine"].as_u64() {
            Some(line) => format!("{path}:{line}"),
            None => path.to_string(),
        };
        if !places.contains(&place) {
            places.push(place);
        }
    }
    places
}

fn said(result: &Value) -> &str {
    result["message"]["text"].as_str().expect("a message")
}

#[test]
fn one_test_taken_out_of_many_files_is_one_finding_that_lists_them_all() {
    let repo = sweep();
    let run = repo.weeder(&["check"]);
    assert_eq!(run.code, 2, "a sweep blocks: {}", run.output());
    let results = results(&run);
    assert_eq!(results.len(), 1, "one act is one finding: {}", run.output());
    let told = &results[0];
    assert_eq!(told["ruleId"], "T1");
    assert_eq!(told["level"], "error");
    assert_eq!(
        places(told),
        SUITES
            .map(|subject| format!("tests/test_{subject}.py:1"))
            .to_vec()
    );
    assert!(
        said(told).starts_with("`test_slots` disappeared from 4 files."),
        "the finding names the test and counts its files: {}",
        said(told)
    );
    // GitHub's code scanning reads the first location of a result and no other,
    // so the message names the rest as well, each once.
    assert!(
        said(told).ends_with(
            " also at tests/test_chat.py:1, tests/test_sticker.py:1, tests/test_voice.py:1."
        ),
        "{}",
        said(told)
    );
    // Both rules that saw it are named, because a person allows each by its own.
    assert!(
        said(told).contains("T1 and T2"),
        "the finding says both rules found it: {}",
        said(told)
    );
    // What each rule counted in each file is still in the log.
    for location in told["locations"].as_array().expect("locations") {
        let text = location["message"]["text"].as_str().expect("its own words");
        let about_cases = text.contains("it declared 2 and now declares 1");
        let about_claims = text.contains("it made 3 and now makes 1");
        assert!(about_cases || about_claims, "{text}");
        let rule = location["properties"]["rule"].as_str();
        assert_eq!(rule, about_claims.then_some("T2"), "{text}");
    }

    let table = repo.weeder(&["check", "--format", "table"]).stdout;
    for subject in SUITES {
        assert!(
            table.contains(&format!("tests/test_{subject}.py:1")),
            "the table names every file:\n{table}"
        );
    }
    assert!(table.ends_with("1 error, 0 warnings, 0 notes\n"), "{table}");

    let comment = repo.weeder(&["check", "--format", "markdown"]).stdout;
    for subject in SUITES {
        assert!(
            comment.contains(&format!("tests/test_{subject}.py:1")),
            "the comment names every file:\n{comment}"
        );
    }
    assert!(comment.contains("weeder found 1 error."), "{comment}");
    assert!(comment.contains("Weeder-allow: T2 <reason>"), "{comment}");
}

#[test]
fn a_test_taken_out_of_one_file_is_one_finding_that_keeps_both_counts() {
    let repo = Repo::init();
    repo.write("tests/test_audio.py", &suite("audio", true));
    repo.commit("a suite");
    repo.write("tests/test_audio.py", &suite("audio", false));
    let run = repo.weeder(&["check"]);
    assert_eq!(run.code, 2);
    let results = results(&run);
    assert_eq!(results.len(), 1, "{}", run.output());
    assert!(said(&results[0]).contains("it declared 2 and now declares 1"));
    assert!(said(&results[0]).contains("it made 3 and now makes 1"));
    assert!(!said(&results[0]).contains(" also at "), "it has one place");
}

#[test]
fn different_tests_taken_out_of_two_files_are_two_acts() {
    let repo = Repo::init();
    let pair = |kept: bool, name: &str| {
        let gone = format!("def test_{name}():\n    assert {name}() == 1\n\n\n");
        format!(
            "{}def test_kept():\n    assert kept()\n",
            if kept { gone } else { String::new() }
        )
    };
    repo.write("tests/test_a.py", &pair(true, "opens"));
    repo.write("tests/test_b.py", &pair(true, "closes"));
    repo.commit("two suites");
    repo.write("tests/test_a.py", &pair(false, "opens"));
    repo.write("tests/test_b.py", &pair(false, "closes"));
    let run = repo.weeder(&["check"]);
    assert_eq!(of(&results(&run), "T1").len(), 2, "{}", run.output());
}

#[test]
fn a_claim_dropped_from_a_test_that_stayed_is_not_told_with_the_test_that_went() {
    let repo = Repo::init();
    let before = "def test_gone():\n    assert one()\n\n\ndef test_kept():\n    assert two()\n    assert three()\n";
    repo.write("tests/test_a.py", before);
    repo.commit("a suite");
    repo.write("tests/test_a.py", "def test_kept():\n    assert two()\n");
    let results = results(&repo.weeder(&["check"]));
    assert_eq!(of(&results, "T1").len(), 1);
    assert_eq!(of(&results, "T2").len(), 1, "three() is dropped by itself");
}

/// Three files that each gain the same marker, and one that gains another.
fn marked() -> Repo {
    let repo = Repo::init();
    for name in ["a", "b", "c", "d"] {
        repo.write(&format!("src/{name}.ts"), "export const one = 1;\n");
    }
    repo.commit("four modules");
    for (name, marker) in [("a", "TODO"), ("b", "TODO"), ("c", "TODO"), ("d", "FIXME")] {
        repo.write(
            &format!("src/{name}.ts"),
            &format!("export const one = 1;\n// {marker}: the {name} half\n"),
        );
    }
    repo
}

#[test]
fn findings_that_say_the_same_of_many_places_are_one_and_another_act_stays_another() {
    let run = marked().weeder(&["check"]);
    assert_eq!(run.code, 2);
    let results = results(&run);
    let told = of(&results, "S1");
    assert_eq!(told.len(), 2, "TODO and FIXME are two: {}", run.output());
    assert_eq!(
        places(told[0]),
        ["src/a.ts:2", "src/b.ts:2", "src/c.ts:2"],
        "every place is named"
    );
    assert!(said(told[0]).contains(" (3 places). "), "{}", said(told[0]));
    assert_eq!(places(told[1]), ["src/d.ts:2"]);
    assert!(!said(told[1]).contains(" places)"), "{}", said(told[1]));
}

/// C5 speaks once a file and counts the lines in it, and the count is the
/// file's: the act is the checker that was told to look away.
#[test]
fn one_checker_told_to_look_away_in_many_files_is_one_finding_whatever_each_file_counts() {
    let repo = Repo::init();
    for name in ["a", "b", "c"] {
        repo.write(&format!("src/{name}.py"), "one = 1\n");
    }
    repo.commit("three modules");
    repo.write(
        "src/a.py",
        "one = 1\ntwo = f(1)  # noqa: UP008\nsix = f(2)  # noqa: UP008\n",
    );
    repo.write("src/b.py", "one = 1\ntwo = f(1)  # noqa: UP008\n");
    repo.write("src/c.py", "one = 1\ntwo = f(1)  # noqa: S101\n");
    let run = repo.weeder(&["check"]);
    let results = results(&run);
    let told = of(&results, "C5");
    assert_eq!(told.len(), 2, "UP008 and S101 are two: {}", run.output());
    assert_eq!(places(told[0]), ["src/a.py:2", "src/b.py:2"]);
    assert!(
        said(told[0]).starts_with("a checker was told to look away: `noqa: UP008` in 2 files. "),
        "{}",
        said(told[0])
    );
    let own = told[0]["locations"][0]["message"]["text"].as_str();
    assert!(
        own.is_some_and(|own| own.contains("on 2 lines of this file")),
        "what each file counted stays: {own:?}"
    );
}

#[test]
fn an_allowance_on_one_place_leaves_the_others_blocking() {
    let repo = marked();
    repo.write(
        "src/b.ts",
        "export const one = 1;\n// TODO: the b half, weeder-allow S1: tracked elsewhere\n",
    );
    let run = repo.weeder(&["check"]);
    assert_eq!(run.code, 2);
    let results = results(&run);
    let told = of(&results, "S1");
    let blocking: Vec<&Value> = told
        .iter()
        .copied()
        .filter(|result| result["level"] == "error")
        .collect();
    assert_eq!(places(blocking[0]), ["src/a.ts:2", "src/c.ts:2"]);
    let allowed: Vec<&Value> = told
        .iter()
        .copied()
        .filter(|result| result["level"] == "note")
        .collect();
    assert_eq!(allowed.len(), 1);
    assert_eq!(places(allowed[0]), ["src/b.ts:2"]);
}

#[test]
fn a_trailer_for_one_of_the_two_rules_still_leaves_the_other_blocking() {
    let repo = sweep();
    repo.pending_message("Take the slots tests out\n\nWeeder-allow: T1 one test holds them all\n");
    let run = repo.weeder(&["check"]);
    assert_eq!(run.code, 2, "T2 is not allowed: {}", run.output());
    let told = results(&run);
    assert_eq!(of(&told, "T2").len(), 1);
    assert_eq!(of(&told, "T2")[0]["level"], "error");
    assert_eq!(of(&told, "T1")[0]["level"], "note");

    repo.pending_message(
        "Take the slots tests out\n\nWeeder-allow: T1 one test holds them all\nWeeder-allow: T2 one test holds them all\n",
    );
    assert_eq!(repo.weeder(&["check"]).code, 0);
}

#[test]
fn a_rule_that_is_off_by_default_speaks_only_where_a_repository_asks() {
    for rule in ["T12", "M1"] {
        let level = |run: &Run| -> Vec<String> {
            of(&results(run), rule)
                .iter()
                .map(|result| result["level"].as_str().expect("a level").to_string())
                .collect()
        };
        let laws = tempfile::TempDir::new().expect("a directory for the law");
        let repo = common::fixture(rule, "ts", "fire");
        let printed = repo.weeder(&["rules"]).stdout;
        let row = printed
            .lines()
            .find(|line| line.split_whitespace().next() == Some(rule))
            .expect("the catalogue prints the rule");
        assert_eq!(row.split_whitespace().nth(1), Some("off"), "{row}");
        assert_eq!(level(&repo.weeder(&["check"])), Vec::<String>::new());
        for (written, reported) in [("warn", "warning"), ("block", "error")] {
            let law = laws.path().join("weeder.toml");
            let law = law.to_str().expect("a path").to_string();
            std::fs::write(&law, format!("[rules]\n{rule} = \"{written}\"\n")).expect("the law");
            let run = repo.weeder(&["check", "--config", &law]);
            assert_eq!(level(&run), [reported], "{rule} = {written}");
            std::fs::write(
                &law,
                format!(
                    "[[overrides]]\npaths = [\"**/*.ts\"]\nrules = {{ {rule} = \"{written}\" }}\n"
                ),
            )
            .expect("the law");
            let run = repo.weeder(&["check", "--config", &law]);
            assert_eq!(level(&run), [reported], "{rule} = {written} under a path");
        }
    }
}
