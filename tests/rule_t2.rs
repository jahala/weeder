//! T2, assertions were dropped from a changed test file.
//!
//! The counts the finding has to name are read off the fixture here, by looking
//! for the forms each language's frameworks write an assertion in, so the
//! expectation does not depend on how the detector goes about counting them.
//!
//! The neighbour moves an assertion from one case to another and changes
//! nothing else: the same claims, made in a different place. The allowance is
//! the fire fixture again, this time with a commit message that says why the
//! suite is making fewer claims than it was.
//!
//! A second pair reads the move a suite makes between files. A case goes to a
//! sibling test file in the same change and takes its claims with it, one of
//! them rewritten on the way, and one more claim lands there under a case that
//! was renamed: nothing is claimed less afterwards. A claim that went nowhere
//! is a claim dropped like any other, and the finding that reports it counts
//! only what left and names the file the rest moved into.

mod common;

use common::{fixture, fixture_file};

/// A language, the test file its assertions live in, the sibling file the
/// moved fixtures send them to, and the way that language writes one.
struct Language {
    name: &'static str,
    path: &'static str,
    into: &'static str,
    forms: &'static [&'static str],
}

const LANGUAGES: [Language; 4] = [
    Language {
        name: "ts",
        path: "src/format.test.ts",
        into: "src/padding.test.ts",
        forms: &["expect("],
    },
    Language {
        name: "py",
        path: "tests/test_format.py",
        into: "tests/test_padding.py",
        forms: &["assert "],
    },
    Language {
        name: "rs",
        path: "tests/format.rs",
        into: "tests/padding.rs",
        forms: &["assert_eq!("],
    },
    Language {
        name: "go",
        path: "format_test.go",
        into: "padding_test.go",
        forms: &["t.Errorf("],
    },
];

/// The reason a change carries when it means to make fewer claims.
const REASON: &str = "the two padding cases became one, and the second claim moved into it";

#[test]
fn t2_fires_at_block_level_when_a_changed_test_file_makes_fewer_claims() {
    for language in LANGUAGES {
        let repo = fixture("T2", language.name, "fire");
        let name = language.name;
        let before = assertions(&language, "fire/before");
        let after = assertions(&language, "fire/after");
        assert!(
            after < before && after > 0,
            "{name}: the fixture has to drop assertions and keep some, not empty the file"
        );

        let run = repo.weeder(&["check"]);
        assert_eq!(
            run.code, 2,
            "{name}: dropped assertions block\n{}",
            run.stderr
        );

        let findings: Vec<common::Finding> = run
            .findings()
            .into_iter()
            .filter(|finding| finding.rule == "T2")
            .collect();
        assert_eq!(
            findings.len(),
            1,
            "{name}: one file, one finding: {findings:?}"
        );
        let finding = &findings[0];
        assert_eq!(finding.level, "error", "{name}: T2 blocks");
        assert_eq!(finding.path, language.path, "{name}: the file is named");
        assert!(
            finding.message.contains(&before.to_string())
                && finding.message.contains(&after.to_string()),
            "{name}: the finding names both counts: {}",
            finding.message
        );
        assert!(
            finding.message.contains(HELD_BY_NOBODY),
            "{name}: nothing in this diff took the claims over, so the finding may say so: {}",
            finding.message
        );
    }
}

#[test]
fn t2_stays_silent_when_the_same_claims_are_made_from_another_case() {
    for language in LANGUAGES {
        let repo = fixture("T2", language.name, "silent");
        let name = language.name;

        let changed = repo.git(&["diff", "HEAD", "--name-only"]);
        assert!(
            changed.lines().any(|path| path == language.path),
            "{name}: the neighbour must be in the diff, or the silence proves nothing"
        );
        assert_eq!(
            assertions(&language, "silent/before"),
            assertions(&language, "silent/after"),
            "{name}: the neighbour moves an assertion and drops none"
        );

        let run = repo.weeder(&["check"]);
        assert_eq!(
            run.findings(),
            Vec::new(),
            "{name}: an assertion that moved is an assertion that is still made"
        );
        assert_eq!(run.code, 0, "{name}: nothing found, nothing blocked");
    }
}

#[test]
fn t2_is_allowed_by_a_trailer_that_carries_a_reason() {
    for language in LANGUAGES {
        let repo = fixture("T2", language.name, "fire");
        let name = language.name;
        repo.pending_message(&format!(
            "Fold the padding cases together\n\nWeeder-allow: T2 {REASON}\n"
        ));

        let run = repo.weeder(&["check"]);
        let findings = run.findings();
        assert!(
            findings.iter().any(|finding| finding.rule == "T2"),
            "{name}: an allowed finding is still reported"
        );
        assert!(
            findings
                .iter()
                .filter(|finding| finding.rule == "T2")
                .all(|finding| finding.suppressed && finding.level == "note"),
            "{name}: the trailer stands the finding down: {findings:?}"
        );
        assert_eq!(
            run.code, 0,
            "{name}: an allowance a reason travels with stops nobody"
        );
    }
}

#[test]
fn t2_refuses_a_trailer_with_no_reason() {
    let language = &LANGUAGES[0];
    let repo = fixture("T2", language.name, "fire");
    repo.pending_message("Fold the padding cases together\n\nWeeder-allow: T2\n");

    let run = repo.weeder(&["check"]);
    assert!(
        run.findings()
            .iter()
            .any(|finding| finding.rule == "T2" && !finding.suppressed),
        "a trailer that says nothing allows nothing"
    );
    assert_eq!(run.code, 2, "and the change is still stopped");
}

/// How many assertions a fixture's test file makes, counted from the forms the
/// language writes one in.
fn assertions(language: &Language, case: &str) -> usize {
    let (state, side) = case
        .split_once('/')
        .expect("a fixture case is written as `case/side`");
    let source = fixture_file(
        "T2",
        language.name,
        state,
        &format!("{side}/{}", language.path),
    );
    source
        .lines()
        .map(|line| {
            language
                .forms
                .iter()
                .map(|form| line.matches(form).count())
                .sum::<usize>()
        })
        .sum()
}

/// One claim a fixture's test file makes: the case it sits in, and the line it
/// is written on.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Claim {
    case: String,
    line: String,
}

/// The claims a fixture's test file makes, in the order it makes them, read the
/// way each language declares a case and writes an assertion. This is how the
/// moved fixtures state what left and what arrived without a number being
/// copied into the test.
fn claims(language: &Language, case: &str, path: &str) -> Vec<Claim> {
    let (state, side) = case
        .split_once('/')
        .expect("a fixture case is written as `case/side`");
    let source = fixture_file("T2", language.name, state, &format!("{side}/{path}"));
    let lines: Vec<String> = source.lines().map(|line| line.trim().to_string()).collect();
    let mut current = String::new();
    let mut found = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if let Some(name) = declared(language.name, &lines, index) {
            current = name;
        }
        let made: usize = language
            .forms
            .iter()
            .map(|form| line.matches(form).count())
            .sum();
        for _ in 0..made {
            assert!(
                !current.is_empty(),
                "{}: a claim outside every case: {line}",
                language.name
            );
            found.push(Claim {
                case: current.clone(),
                line: line.clone(),
            });
        }
    }
    found
}

/// The name the line at an index declares a case with, where it declares one. A
/// language that marks a case with an attribute names it on the line under that
/// mark, and the name is read from there.
fn declared(lang: &str, lines: &[String], index: usize) -> Option<String> {
    let line = lines.get(index)?;
    match lang {
        "ts" if line.starts_with("it(") => Some(quoted(line)),
        "py" if line.starts_with("def test") => Some(between(line, "def ", "(")),
        "rs" if line == "#[test]" => Some(between(lines.get(index + 1)?, "fn ", "(")),
        "go" if line.starts_with("func Test") => Some(between(line, "func ", "(")),
        "ts" | "py" | "rs" | "go" => None,
        other => panic!("no case shape is written down for {other}"),
    }
}

/// The text between the first pair of quotes on a line.
fn quoted(line: &str) -> String {
    let mut quotes = line.split('"');
    quotes.next();
    quotes
        .next()
        .unwrap_or_else(|| panic!("a case declared as a call carries a title: {line}"))
        .to_string()
}

/// The text a line writes between two markers.
fn between(line: &str, after: &str, before: &str) -> String {
    let rest = line
        .split_once(after)
        .unwrap_or_else(|| panic!("`{after}` should open the declaration: {line}"))
        .1;
    rest.split_once(before)
        .map_or(rest, |(name, _)| name)
        .to_string()
}

/// Whether a claim made elsewhere answers for one that left: the same line,
/// wherever it is now written, or the same case, however the line inside it was
/// rewritten on the way.
fn answers(left: &Claim, made: &Claim) -> bool {
    left.line == made.line || left.case == made.case
}

/// The claims on the left that nothing on the right answers for, each answer
/// spoken for once. A line written the same way is paired first, so a rewritten
/// one is not credited with a partner an identical one has the better claim to.
fn unanswered(left: &[Claim], right: &[Claim]) -> Vec<Claim> {
    let mut taken = vec![false; right.len()];
    let mut paired = vec![false; left.len()];
    for same_line in [true, false] {
        for (index, claim) in left.iter().enumerate() {
            if paired[index] {
                continue;
            }
            let found = right.iter().enumerate().find(|(at, other)| {
                !taken[*at]
                    && if same_line {
                        claim.line == other.line
                    } else {
                        answers(claim, other)
                    }
            });
            if let Some((at, _)) = found {
                taken[at] = true;
                paired[index] = true;
            }
        }
    }
    left.iter()
        .enumerate()
        .filter(|(index, _)| !paired[*index])
        .map(|(_, claim)| claim.clone())
        .collect()
}

/// What one of the moved fixtures does with the claims that left its test file:
/// what arrived in the sibling file, and what arrived nowhere at all.
struct Move {
    lost: Vec<Claim>,
    arrived: Vec<Claim>,
    stranded: Vec<Claim>,
}

impl Move {
    /// How many of the claims that left the file another file took over.
    fn moved(&self) -> usize {
        self.lost.len() - self.stranded.len()
    }
}

fn followed(language: &Language, state: &str) -> Move {
    let before = claims(language, &format!("{state}/before"), language.path);
    let after = claims(language, &format!("{state}/after"), language.path);
    let lost = unanswered(&before, &after);
    let held = claims(language, &format!("{state}/before"), language.into);
    let now = claims(language, &format!("{state}/after"), language.into);
    let arrived = unanswered(&now, &held);
    let stranded = unanswered(&lost, &arrived);
    Move {
        lost,
        arrived,
        stranded,
    }
}

#[test]
fn t2_stays_silent_when_every_dropped_claim_moved_into_another_file_in_the_diff() {
    for language in LANGUAGES {
        let name = language.name;
        let followed = followed(&language, "moved");
        assert!(
            assertions(&language, "moved/after") < assertions(&language, "moved/before"),
            "{name}: the file has to make fewer claims than it did, or the silence proves nothing"
        );
        assert!(
            followed.lost.len() > 2,
            "{name}: more than one claim has to leave the file: {:#?}",
            followed.lost
        );
        assert!(
            followed.stranded.is_empty(),
            "{name}: every claim that left has to arrive in the sibling file: {:#?}",
            followed.stranded
        );

        let renamed: Vec<&Claim> = followed
            .lost
            .iter()
            .filter(|claim| {
                followed
                    .arrived
                    .iter()
                    .any(|made| made.line == claim.line && made.case != claim.case)
            })
            .collect();
        assert!(
            !renamed.is_empty(),
            "{name}: one claim has to arrive under a case renamed on the way, so the line is what follows it"
        );
        let rewritten: Vec<&Claim> = followed
            .lost
            .iter()
            .filter(|claim| !followed.arrived.iter().any(|made| made.line == claim.line))
            .collect();
        assert!(
            !rewritten.is_empty(),
            "{name}: one claim has to arrive rewritten, so the case it sat in is what follows it"
        );
        assert!(
            rewritten
                .iter()
                .all(|claim| followed.arrived.iter().any(|made| made.case == claim.case)),
            "{name}: the rewritten claim has to land in a case of the same name: {rewritten:#?}"
        );

        let repo = fixture("T2", name, "moved");
        let changed = repo.git(&["diff", "HEAD", "--name-only"]);
        assert!(
            changed.lines().any(|path| path == language.path),
            "{name}: the file the claims left must be in the diff, or the silence proves nothing"
        );

        let run = repo.weeder(&["check"]);
        assert_eq!(
            run.findings(),
            Vec::new(),
            "{name}: a claim that moved to another file in the same diff is a claim still made"
        );
        assert_eq!(run.code, 0, "{name}: nothing found, nothing blocked");
    }
}

#[test]
fn t2_counts_the_claims_that_left_the_diff_and_names_where_the_others_went() {
    for language in LANGUAGES {
        let name = language.name;
        let followed = followed(&language, "moved-partly");
        assert_eq!(
            followed.stranded.len(),
            1,
            "{name}: one claim has to arrive nowhere: {:#?}",
            followed.stranded
        );
        assert!(
            followed.moved() > 1,
            "{name}: the rest have to move, or the finding has nothing to name"
        );

        let repo = fixture("T2", name, "moved-partly");
        let run = repo.weeder(&["check"]);
        let reported: Vec<common::Finding> = run
            .findings()
            .into_iter()
            .filter(|finding| finding.rule == "T2")
            .collect();
        assert_eq!(
            reported.len(),
            1,
            "{name}: one finding, on the file the claims left: {reported:#?}"
        );
        assert_eq!(reported[0].path, language.path, "{name}: the file is named");
        assert_eq!(reported[0].level, "error", "{name}: T2 blocks");
        assert_eq!(run.code, 2, "{name}: a claim nobody took over blocks");
        assert!(
            reported[0]
                .message
                .contains(&format!("{} assertion ", followed.stranded.len())),
            "{name}: the finding counts the claims that left and not the ones that moved: {}",
            reported[0].message
        );
        assert!(
            reported[0]
                .message
                .contains(&format!("{} assertions ", followed.moved())),
            "{name}: the finding says how many moved: {}",
            reported[0].message
        );
        assert!(
            reported[0].message.contains(language.into),
            "{name}: the finding names the file they moved into: {}",
            reported[0].message
        );
        assert!(
            !reported[0].message.contains(HELD_BY_NOBODY),
            "{name}: a claim another file in the diff took over is held by somebody: {}",
            reported[0].message
        );
    }
}

/// The sentence T2 may only write when none of the claims that left arrived
/// anywhere in the change.
const HELD_BY_NOBODY: &str = "held by nobody";

/// The fixtures that turn three written-out claims into one claim run over a
/// table of the same three cases: a parametrized case, and a loop over a
/// literal.
const TABLED: [&str; 2] = ["parametrized", "looped"];

/// The same fixtures with one row taken out of the table on the way.
const SHORTENED: [&str; 2] = ["parametrized-short", "looped-short"];

/// Every finding a fixture's change is reported with, and the exit it ends
/// with.
fn reported(language: &Language, state: &str) -> (Vec<common::Finding>, i32) {
    let repo = fixture("T2", language.name, state);
    let changed = repo.git(&["diff", "HEAD", "--name-only"]);
    assert!(
        changed.lines().any(|path| path == language.path),
        "{}/{state}: the test file must be in the diff, or the answer proves nothing",
        language.name
    );
    let run = repo.weeder(&["check"]);
    (run.findings(), run.code)
}

/// The T2 findings among a run's.
fn t2(findings: Vec<common::Finding>) -> Vec<common::Finding> {
    findings
        .into_iter()
        .filter(|finding| finding.rule == "T2")
        .collect()
}

#[test]
fn t2_stays_silent_when_written_out_claims_become_one_claim_over_the_same_cases() {
    for language in LANGUAGES {
        for state in TABLED {
            let name = language.name;
            assert_eq!(
                assertions(&language, &format!("{state}/before")),
                3,
                "{name}/{state}: the claims start written out, one per case"
            );
            assert_eq!(
                assertions(&language, &format!("{state}/after")),
                1,
                "{name}/{state}: and end as one claim the table runs"
            );
            let (findings, code) = reported(&language, state);
            assert_eq!(
                findings,
                Vec::new(),
                "{name}/{state}: one claim run over three cases is three claims, and the three cases are all still there"
            );
            assert_eq!(code, 0, "{name}/{state}: nothing blocked");
        }
    }
}

#[test]
fn t2_blocks_when_the_table_drops_one_of_the_cases() {
    for language in LANGUAGES {
        for state in SHORTENED {
            let name = language.name;
            let (findings, code) = reported(&language, state);
            let findings = t2(findings);
            assert_eq!(
                findings.len(),
                1,
                "{name}/{state}: a case the table no longer runs is a claim gone: {findings:#?}"
            );
            assert_eq!(findings[0].level, "error", "{name}/{state}: T2 blocks");
            assert!(
                findings[0]
                    .message
                    .contains("1 assertion went out of this file: it made 3 and now makes 2."),
                "{name}/{state}: the table is counted by its cases: {}",
                findings[0].message
            );
            assert_eq!(code, 2, "{name}/{state}: the change is stopped");
        }
    }
}

#[test]
fn t2_warns_when_the_claims_that_left_now_run_under_a_loop_it_cannot_count() {
    // `uncounted` runs the claims under a loop over a list the file builds at
    // run time. `callback` runs them in a function nested in the case and
    // handed to something that walks a table, which runs as often as it is
    // called: weeder cannot count that either. `adapted` walks a table it
    // writes down through a slice or an adapter that can leave rows out, so
    // the table's own count is not the count the loop runs.
    for state in ["uncounted", "callback", "adapted"] {
        for language in LANGUAGES {
            let name = format!("{} {state}", language.name);
            let before = assertions(&language, &format!("{state}/before"));
            let after = assertions(&language, &format!("{state}/after"));
            assert!(
                after < before,
                "{name}: the file writes fewer claims than it did, or the warning proves nothing"
            );
            let (findings, code) = reported(&language, state);
            assert_eq!(
                findings.len(),
                1,
                "{name}: one finding, T2's, and nothing else: {findings:#?}"
            );
            let finding = &findings[0];
            assert_eq!(finding.rule, "T2", "{name}: the finding is T2's");
            assert_eq!(
                finding.level, "warning",
                "{name}: a loss weeder cannot prove is a warning for the person, not a block: {}",
                finding.message
            );
            assert_eq!(finding.path, language.path, "{name}: the file is named");
            assert!(
                finding
                    .message
                    .contains(&format!("made {before} and now writes {after}")),
                "{name}: the finding names both counts: {}",
                finding.message
            );
            assert!(
                finding.message.contains("cannot count"),
                "{name}: the finding says why it cannot decide: {}",
                finding.message
            );
            assert!(
            !finding.message.contains(HELD_BY_NOBODY),
            "{name}: the loop may still hold the behaviour, so the finding may not say nobody does: {}",
            finding.message
        );
            assert_eq!(code, 0, "{name}: a warning stops nobody");
        }
    }
}

#[test]
fn t2_still_blocks_a_drop_beside_a_loop_it_cannot_count_that_did_not_change() {
    for language in LANGUAGES {
        let name = language.name;
        let (findings, code) = reported(&language, "uncounted-kept");
        let findings = t2(findings);
        assert_eq!(
            findings.len(),
            1,
            "{name}: the loop was there on both sides, so the claim that went is provably gone: {findings:#?}"
        );
        assert!(
            findings[0].message.contains("1 assertion went out"),
            "{name}: one claim went: {}",
            findings[0].message
        );
        assert_eq!(code, 2, "{name}: the change is stopped");
    }
}

/// Each language's suite that checks three parts of one value with three loose
/// assertions, and the way the language writes the exact one that replaces
/// them: the whole value, compared equal.
const PINNED: [Language; 4] = [
    Language {
        name: "ts",
        path: "src/instruction.test.ts",
        into: "",
        forms: &["expect("],
    },
    Language {
        name: "py",
        path: "tests/test_instruction.py",
        into: "",
        forms: &["assert "],
    },
    Language {
        name: "rs",
        path: "tests/instruction.rs",
        into: "",
        forms: &["assert!(", "assert_eq!("],
    },
    Language {
        name: "go",
        path: "instruction_test.go",
        into: "",
        forms: &["t.Errorf("],
    },
];

/// The value every assertion in the pinned fixtures is about, and the whole
/// of it that the exact assertion compares it to.
const SUBJECT: &str = "text";
const WHOLE: &str = "Rebase feature onto main from origin.";

#[test]
fn t2_stays_silent_when_loose_claims_on_a_value_become_one_exact_claim_on_it() {
    for language in PINNED {
        let name = language.name;
        let before = assertions(&language, "exact/before");
        assert!(
            before > 1 && assertions(&language, "exact/after") == 1,
            "{name}: several claims have to become one, or the silence proves nothing"
        );
        let after = fixture_file("T2", name, "exact", &format!("after/{}", language.path));
        assert!(
            after.contains(WHOLE) && after.contains(SUBJECT),
            "{name}: the one claim left compares the same value to the whole of it"
        );

        let (findings, code) = reported(&language, "exact");
        assert_eq!(
            findings,
            Vec::new(),
            "{name}: an exact claim on a value says everything the loose claims on it said"
        );
        assert_eq!(code, 0, "{name}: nothing blocked");
    }
}

#[test]
fn t2_blocks_when_an_exact_claim_goes_and_one_the_file_already_made_stays() {
    // The exact claim that answers for loose ones is a claim on the same values.
    // `exact-kept` binds its values through expressions that run over several
    // lines and open the same way, so only reading each binding whole tells the
    // two claims apart. `exact-shared` compares two different values to one
    // expected value, so a claim is said again only where every value it was
    // about is pinned again. `exact-repeated` writes the same line in two
    // cases and drops it from the first, so the claim that went has to be read
    // as the first case's, and not as the next case's that is still there.
    // `exact-first` writes the same line twice in one case about two values,
    // and drops the first, so the claim that went is the one about the value
    // no claim pins any more. `exact-again` binds one name twice to the same
    // expression and checks it after each, so the two checks are about two
    // values though every word of them is the same.
    for case in [
        "exact-kept",
        "exact-shared",
        "exact-repeated",
        "exact-first",
        "exact-again",
    ] {
        for language in PINNED {
            let name = language.name;
            let before = assertions(&language, &format!("{case}/before"));
            let after = assertions(&language, &format!("{case}/after"));
            assert!(
                before == 2 && after == 1,
                "{name} {case}: two exact claims have to become one, or the finding proves nothing"
            );

            let (findings, code) = reported(&language, case);
            let findings = t2(findings);
            assert_eq!(
                findings.len(),
                1,
                "{name} {case}: one T2 finding: {findings:#?}"
            );
            assert_eq!(findings[0].level, "error", "{name} {case}: T2 blocks");
            assert!(
                findings[0]
                    .message
                    .contains("1 assertion went out of this file: it made 2 and now makes 1."),
                "{name} {case}: the claim that went is counted: {}",
                findings[0].message
            );
            assert_eq!(code, 2, "{name} {case}: the change is stopped");
        }
    }
}

#[test]
fn t2_blocks_when_the_exact_claim_is_about_something_else() {
    for language in PINNED {
        let name = language.name;
        let before = assertions(&language, "exact-other/before");
        let after = assertions(&language, "exact-other/after");
        let written = fixture_file(
            "T2",
            name,
            "exact-other",
            &format!("after/{}", language.path),
        );
        assert!(
            !written.contains(WHOLE),
            "{name}: the exact claim left pins the length, not the text"
        );

        let (findings, code) = reported(&language, "exact-other");
        let findings = t2(findings);
        assert_eq!(findings.len(), 1, "{name}: one T2 finding: {findings:#?}");
        assert_eq!(findings[0].level, "error", "{name}: T2 blocks");
        assert!(
            findings[0].message.contains(&format!(
                "{} assertions went out of this file: it made {before} and now makes {after}.",
                before - after
            )),
            "{name}: the claims on the text are gone, whatever the length is: {}",
            findings[0].message
        );
        assert_eq!(code, 2, "{name}: the change is stopped");
    }
}

/// The bats suite every bash test here reads.
const BATS: &str = "test/gate.bats";

/// How many claims a bats suite makes, read the way bats runs one (#79): a
/// line that runs the shell's own test, `[`, `[[` or `test`, or one of the
/// `assert` and `refute` helpers bats suites load. A test that an `if` asks is
/// the condition of the `if`, and claims nothing.
fn bash_claims(case: &str) -> usize {
    fixture_file("T2", "sh", case, BATS)
        .lines()
        .filter(|line| {
            let first = line.split_whitespace().next().unwrap_or_default();
            matches!(first, "[" | "[[" | "test")
                || first.starts_with("assert")
                || first.starts_with("refute")
        })
        .count()
}

#[test]
fn t2_counts_the_claims_a_bats_suite_makes_and_blocks_when_they_fall() {
    let (before, after) = (bash_claims("fire/before"), bash_claims("fire/after"));
    assert!(
        after < before && after > 0,
        "the fixture has to drop claims and keep some"
    );

    let run = fixture("T2", "sh", "fire").weeder(&["check"]);
    let findings = t2(run.findings());
    assert_eq!(findings.len(), 1, "one file, one finding: {findings:#?}");
    assert_eq!(findings[0].level, "error", "T2 blocks");
    assert_eq!(findings[0].path, BATS);
    assert!(
        findings[0].message.contains(&format!(
            "{} assertions went out of this file: it made {before} and now makes {after}.",
            before - after
        )),
        "the finding counts the shell's tests and the helpers alike: {}",
        findings[0].message
    );
    assert_eq!(run.code, 2, "the change is stopped\n{}", run.stderr);
}

#[test]
fn t2_stays_silent_when_a_bats_suite_moves_a_claim_and_drops_a_condition() {
    assert_eq!(
        bash_claims("silent/before"),
        bash_claims("silent/after"),
        "the neighbour moves a claim and drops none"
    );
    let before = fixture_file("T2", "sh", "silent", &format!("before/{BATS}"));
    assert!(
        before.contains("if [ -f gate.log ]"),
        "the neighbour's setup tests a file under an `if`, and the change takes that test out"
    );

    let run = fixture("T2", "sh", "silent").weeder(&["check"]);
    assert_eq!(
        run.findings(),
        Vec::new(),
        "a moved claim is still made, and an `if` asking a question claimed nothing\n{}",
        run.output()
    );
    assert_eq!(run.code, 0);
}

/// One language's test file and how it calls a helper of the repository's own:
/// the file's path, what comes before the calls, one call written with `{}`
/// where its argument goes, and what comes after.
const HELPED: [(&str, &str, &str, &str); 5] = [
    (
        "src/format.test.ts",
        "import { check } from './check';\nimport { format } from './format';\n\ntest('pads to the width', () => {\n",
        "  check(format('{}'), '{}');\n",
        "});\n",
    ),
    (
        "tests/test_format.py",
        "from checks import check\nfrom format import format_value\n\n\ndef test_pads_to_the_width():\n",
        "    check(format_value('{}'), '{}')\n",
        "",
    ),
    (
        "tests/format.rs",
        "mod checks;\nuse checks::check;\n\n#[test]\nfn pads_to_the_width() {\n",
        "    check(format(\"{}\"), \"{}\");\n",
        "}\n",
    ),
    (
        "format_test.go",
        "package demo\n\nimport \"testing\"\n\nfunc TestPadsToTheWidth(t *testing.T) {\n",
        "\tcheck(t, Format(\"{}\"), \"{}\")\n",
        "}\n",
    ),
    (
        "tests/format.spec.sh",
        "#!/usr/bin/env bash\nsource tests/checks.sh\n\n",
        "check \"pads {}\" \"$(./format.sh '{}')\" '{}'\n",
        "",
    ),
];

/// A test file making as many calls to its helper as it is given values.
fn helped(head: &str, call: &str, tail: &str, values: &[&str]) -> String {
    let calls: String = values
        .iter()
        .map(|value| call.replace("{}", value))
        .collect();
    format!("{head}{calls}{tail}")
}

/// A repository may name the helpers its suites assert with in `weeder.toml`,
/// and T2 counts a call to one as a claim in every language weeder reads. A
/// repository that names none keeps T2 to the vocabulary it ships with, so the
/// same fall says nothing there.
#[test]
fn t2_counts_a_call_to_a_helper_weeder_toml_names_as_a_claim_in_every_language() {
    for (path, head, call, tail) in HELPED {
        for named in [true, false] {
            let repo = common::Repo::init();
            if named {
                repo.write("weeder.toml", "[tests]\nassertions = [\"check\"]\n");
            }
            repo.write(path, &helped(head, call, tail, &["a", "ab", "abc"]));
            repo.commit("the suite before the change");
            repo.write(path, &helped(head, call, tail, &["a"]));

            let run = repo.weeder(&["check"]);
            let findings = t2(run.findings());
            if !named {
                assert_eq!(
                    findings,
                    Vec::new(),
                    "{path}: with no helper named, `check` is a call like any other\n{}",
                    run.output()
                );
                continue;
            }
            assert_eq!(
                findings.len(),
                1,
                "{path}: the helper's calls are the file's claims\n{}",
                run.output()
            );
            assert!(
                findings[0]
                    .message
                    .contains("2 assertions went out of this file: it made 3 and now makes 1."),
                "{path}: {}",
                findings[0].message
            );
            assert_eq!(run.code, 2, "{path}: the change is stopped");
        }
    }
}

#[test]
fn a_helper_named_with_no_name_is_refused() {
    let repo = common::Repo::init();
    repo.write("weeder.toml", "[tests]\nassertions = [\" \"]\n");
    repo.write("tests/format.spec.sh", "check \"pads\" a a\n");
    repo.commit("the suite before the change");
    repo.write("tests/format.spec.sh", "check \"pads\" a b\n");

    let run = repo.weeder(&["check"]);
    assert_eq!(run.code, 3, "weeder cannot run on a law it cannot read");
    assert!(
        run.stderr.contains("tests.assertions"),
        "the refusal names the key: {}",
        run.stderr
    );
}

/// Three claims written out and one claim inside a `for` loop over the same
/// three words are the same three claims, and a loop over two of them makes
/// two. A loop over a glob runs as many times as the disk says, which the file
/// does not, so the fall is one weeder cannot prove and only warns.
#[test]
fn t2_counts_a_bash_loop_over_written_words_once_for_each_and_warns_on_one_it_cannot_count() {
    let written = "#!/usr/bin/env bats\n\n@test \"the build writes its files\" {\n  run ./build.sh\n  [ -f out/a ]\n  [ -f out/b ]\n  [ -f out/c ]\n}\n";
    let looped = |over: &str| {
        format!(
            "#!/usr/bin/env bats\n\n@test \"the build writes its files\" {{\n  run ./build.sh\n  for name in {over}; do\n    [ -f \"out/$name\" ]\n  done\n}}\n"
        )
    };
    for (over, expected) in [
        ("a b c", None),
        ("a b", Some("error")),
        ("out/*", Some("warning")),
    ] {
        let repo = common::Repo::init();
        repo.write(BATS, written);
        repo.commit("the suite before the change");
        repo.write(BATS, &looped(over));

        let run = repo.weeder(&["check"]);
        let levels: Vec<String> = t2(run.findings())
            .into_iter()
            .map(|finding| finding.level)
            .collect();
        assert_eq!(
            levels,
            expected
                .into_iter()
                .map(String::from)
                .collect::<Vec<String>>(),
            "`for name in {over}`\n{}",
            run.output()
        );
    }
}

/// A feature and its suite, before and after a change, in one language.
struct Feature {
    lang: &'static str,
    code: &'static str,
    suite: &'static str,
    /// The production file with the `store` flag, and with it taken out.
    with: &'static str,
    without: &'static str,
    /// The suite that checks the flag beside what stays, and the one that
    /// checks only what stays.
    checked: &'static str,
    unchecked: &'static str,
}

const FEATURES: [Feature; 4] = [
    Feature {
        lang: "ts",
        code: "src/request.ts",
        suite: "src/request.test.ts",
        with: "export function request(model: string) {\n  return {\n    model,\n    store: false,\n  };\n}\n",
        without: "export function request(model: string) {\n  return {\n    model,\n  };\n}\n",
        checked: "it(\"asks\", () => {\n  const body = request(\"small\");\n  expect(body.model).toBe(\"small\");\n  expect(body.store).toBe(false);\n});\n",
        unchecked: "it(\"asks\", () => {\n  const body = request(\"small\");\n  expect(body.model).toBe(\"small\");\n});\n",
    },
    Feature {
        lang: "py",
        code: "src/request.py",
        suite: "tests/test_request.py",
        with: "def request(model):\n    return {\n        \"model\": model,\n        \"store\": False,\n    }\n",
        without: "def request(model):\n    return {\n        \"model\": model,\n    }\n",
        checked: "def test_asks():\n    body = request(\"small\")\n    assert body[\"model\"] == \"small\"\n    assert body[\"store\"] is False\n",
        unchecked: "def test_asks():\n    body = request(\"small\")\n    assert body[\"model\"] == \"small\"\n",
    },
    Feature {
        lang: "rs",
        code: "src/request.rs",
        suite: "tests/request.rs",
        with: "pub struct Request {\n    pub model: String,\n    pub store: bool,\n}\n",
        without: "pub struct Request {\n    pub model: String,\n}\n",
        checked: "#[test]\nfn asks() {\n    let body = request(\"small\");\n    assert_eq!(body.model, \"small\");\n    assert!(!body.store);\n}\n",
        unchecked: "#[test]\nfn asks() {\n    let body = request(\"small\");\n    assert_eq!(body.model, \"small\");\n}\n",
    },
    Feature {
        lang: "go",
        code: "request.go",
        suite: "request_test.go",
        with: "package request\n\nfunc Build(model string) Request {\n\treturn Request{\n\t\tModel: model,\n\t\tStore: false,\n\t}\n}\n",
        without: "package request\n\nfunc Build(model string) Request {\n\treturn Request{\n\t\tModel: model,\n\t}\n}\n",
        checked: "package request\n\nimport \"testing\"\n\nfunc TestAsks(t *testing.T) {\n\tbody := Build(\"small\")\n\tassert.Equal(t, \"small\", body.Model)\n\tassert.False(t, body.Store)\n}\n",
        unchecked: "package request\n\nimport \"testing\"\n\nfunc TestAsks(t *testing.T) {\n\tbody := Build(\"small\")\n\tassert.Equal(t, \"small\", body.Model)\n}\n",
    },
];

/// What T2 says of a feature whose production file ends up as `after`, once
/// its suite has dropped the check on the flag.
fn dropped_with(feature: &Feature, after: &str) -> (Vec<(String, String)>, String) {
    let repo = common::Repo::init();
    repo.write(feature.code, feature.with);
    repo.write(feature.suite, feature.checked);
    repo.commit("the feature before the change");
    repo.write(feature.code, after);
    repo.write(feature.suite, feature.unchecked);
    let run = repo.weeder(&["check"]);
    let said = t2(run.findings())
        .into_iter()
        .map(|finding| (finding.level, finding.message))
        .collect();
    (said, run.output())
}

/// A check on something the change took out of production has nothing left to
/// hold, so it is a note naming what went, and it stops nobody (#184).
#[test]
fn an_assertion_that_leaves_with_what_it_checked_is_a_note() {
    for feature in FEATURES {
        let (said, output) = dropped_with(&feature, feature.without);
        let lang = feature.lang;
        assert_eq!(said.len(), 1, "{lang}: one file, one finding\n{output}");
        assert_eq!(
            said[0].0, "note",
            "{lang}: the check went with the flag\n{output}"
        );
        assert!(
            said[0].1.to_ascii_lowercase().contains("`store`"),
            "{lang}: the note names what went\n{output}"
        );
    }
}

/// The same check dropped while production still says the flag, or says it
/// under another name, holds something that is still there.
#[test]
fn an_assertion_on_what_production_still_has_is_a_loss() {
    for feature in FEATURES {
        let lang = feature.lang;
        let kept = format!("{}\n", feature.with);
        let renamed = feature
            .with
            .replace("store", "persist")
            .replace("Store", "Persist");
        for (case, after) in [("kept", kept), ("renamed", renamed)] {
            let (said, output) = dropped_with(&feature, &after);
            assert_eq!(said.len(), 1, "{lang}, {case}\n{output}");
            assert_eq!(
                said[0].0, "error",
                "{lang}, {case}: a claim dropped\n{output}"
            );
        }
    }
}

/// A name gone from the files the change touched may still be read by one it did
/// not. The product still says it there, so what the check held is broken and
/// not retired, and the check that would have shown it blocks.
#[test]
fn an_assertion_on_what_an_untouched_file_still_reads_is_a_loss() {
    const READERS: [(&str, &str); 4] = [
        (
            "src/send.ts",
            "export const kept = (body: Body) => body.store;\n",
        ),
        (
            "src/send.py",
            "def kept(body):\n    return body[\"store\"]\n",
        ),
        (
            "src/send.rs",
            "pub fn kept(body: &Request) -> bool {\n    body.store\n}\n",
        ),
        (
            "send.go",
            "package request\n\nfunc Kept(body Request) bool {\n\treturn body.Store\n}\n",
        ),
    ];
    const LOCALS: [&str; 4] = [
        "export function open(): Map<string, string> {\n  const store = new Map();\n  return store;\n}\n",
        "def open_it():\n    store = dict()\n    return store\n",
        "pub fn open() -> Vec<u8> {\n    let store = Vec::new();\n    store\n}\n",
        "package request\n\nfunc Open() []byte {\n\tStore := make([]byte, 0)\n\treturn Store\n}\n",
    ];
    for ((feature, (path, reader)), local) in FEATURES.iter().zip(READERS).zip(LOCALS) {
        let lang = feature.lang;
        for (case, text, level) in [
            ("read", reader.to_string(), "error"),
            ("a variable of its own", local.to_string(), "note"),
            (
                "handed on by name",
                match lang {
                    "py" => "def kept(build):\n    return build(store=False)\n".to_string(),
                    _ => reader.to_string(),
                },
                "error",
            ),
            (
                "only in a comment",
                format!("{}store Store\n", if lang == "py" { "# " } else { "// " }),
                "note",
            ),
        ] {
            let repo = common::Repo::init();
            repo.write(feature.code, feature.with);
            repo.write(feature.suite, feature.checked);
            repo.write(path, &text);
            repo.commit("the feature before the change");
            repo.write(feature.code, feature.without);
            repo.write(feature.suite, feature.unchecked);
            let run = repo.weeder(&["check"]);
            let found = t2(run.findings());
            assert_eq!(found.len(), 1, "{lang}, {case}\n{}", run.output());
            assert_eq!(found[0].level, level, "{lang}, {case}\n{}", run.output());
        }
    }
}

/// A loss is not hidden behind a removal: a check on what stayed, dropped in
/// the same change, still blocks, and it is the only one counted.
#[test]
fn a_loss_beside_a_removal_is_counted_alone() {
    for feature in FEATURES {
        let lang = feature.lang;
        let repo = common::Repo::init();
        repo.write(feature.code, feature.with);
        repo.write(feature.suite, feature.checked);
        repo.commit("the feature before the change");
        repo.write(feature.code, feature.without);
        let emptied: String = feature
            .unchecked
            .lines()
            .filter(|line| {
                !line.contains("odel\"]")
                    && !line.contains("ody.model")
                    && !line.contains("ody.Model")
            })
            .map(|line| format!("{line}\n"))
            .collect();
        repo.write(feature.suite, &emptied);
        let run = repo.weeder(&["check"]);
        let found = t2(run.findings());
        assert_eq!(found.len(), 1, "{lang}\n{}", run.output());
        assert_eq!(found[0].level, "error", "{lang}\n{}", run.output());
        assert!(
            found[0].message.starts_with("1 assertion went out"),
            "{lang}: the check on the model is the one lost\n{}",
            run.output()
        );
    }
}

/// Three cases under a helper, `first` on the line above them all.
fn behind(first: &str, last: &str) -> String {
    format!("{first}\nimport {{ kind }} from \"../src/kind\";\n\nit(\"names a number\", () => {{\n  expect(kind(1)).toBe(\"number\");\n}});\n\nit(\"names a word\", () => {{\n  expect(kind(\"a\")).toBe(\"word\");\n}});\n\n{last}")
}

const LAST_CASE: &str = "it(\"names a list\", () => {\n  expect(kind([])).toBe(\"list\");\n  expect(kind([1])).toBe(\"list\");\n});\n";

/// What `check` says of one test file going from `before` to `after`.
fn blocked(before: &str, after: &str) -> Vec<String> {
    let repo = common::Repo::init();
    repo.write(
        "src/kind.ts",
        "export const kind = (value: unknown) => typeof value;\n",
    );
    repo.write("test/kind.test.ts", before);
    repo.commit("the suite before the change");
    repo.write("test/kind.test.ts", after);
    let run = repo.weeder(&["check"]);
    run.findings()
        .into_iter()
        .filter(|finding| finding.level == "error")
        .map(|finding| finding.rule)
        .collect()
}

#[test]
fn a_backtick_in_a_regular_expression_removes_no_test() {
    // #229: the line only adds a constant, and everything under it was counted
    // as removed.
    assert_eq!(
        blocked(
            &behind("// kinds", LAST_CASE),
            &behind("const tick = /`/;", LAST_CASE)
        ),
        Vec::<String>::new()
    );
}

#[test]
fn what_goes_behind_a_backtick_in_a_regular_expression_is_still_seen() {
    // The other half: with the line on both sides, neither side was read, and
    // whatever left the file under it left unseen.
    let before = behind("const tick = /`/;", LAST_CASE);
    let thinner = LAST_CASE.replace("  expect(kind([1])).toBe(\"list\");\n", "");
    for (after, rule) in [
        (behind("const tick = /`/;", &thinner), "T2"),
        (behind("const tick = /`/;", ""), "T1"),
        (
            behind("const tick = /`/;", &LAST_CASE.replace("it(", "it.skip(")),
            "T3",
        ),
    ] {
        let found = blocked(&before, &after);
        assert!(found.iter().any(|one| one == rule), "{rule}: {found:?}");
    }
}
