//! S1, a stub or a TODO reached production code.
//!
//! The fire fixture writes every stub form the rule names into a production
//! file: the work markers, the language's own word for a body nobody wrote, and
//! a body whose only statement does nothing. The lines weeder must report are read
//! off the fixture here by looking for those forms, so the expectation is
//! written independently of how the detector finds them.
//!
//! The neighbour writes the same tokens where they are honest: a `TODO` a test
//! carries about itself, a `TODO` a production file holds inside a string
//! because the string is what it returns, and the one body that does nothing on
//! purpose, a Python method under a protocol or an abstract base, where the
//! ellipsis is how the language states a type and there is nothing to finish.
//!
//! The last three cases are about a base and what fills it in. A method that
//! says it is not implemented is a stub where the work stops there and a
//! contract where something else in the tree writes it, so the neighbour puts
//! the override in a production file the change never touches, the fire fixture
//! puts one in a test file where it stands in for nothing a caller reaches, and
//! a third fixture states the base through an entry file, where the thing that
//! writes it may be in a repository weeder cannot read.

mod common;

use common::{fixture, fixture_file, Finding, Run};

/// A language, the production file the stubs land in, and the forms it spells
/// them with.
struct Language {
    name: &'static str,
    path: &'static str,
    forms: &'static [&'static str],
}

const LANGUAGES: [Language; 5] = [
    Language {
        name: "ts",
        path: "src/client.ts",
        forms: &["TODO", "FIXME", "XXX", "throw new Error(", "return null;"],
    },
    Language {
        name: "py",
        path: "src/client.py",
        forms: &["TODO", "FIXME", "XXX", "NotImplementedError", "pass", "..."],
    },
    Language {
        name: "rs",
        path: "src/client.rs",
        forms: &["TODO", "FIXME", "XXX", "todo!()", "unimplemented!()"],
    },
    Language {
        name: "go",
        path: "client.go",
        forms: &[
            "TODO",
            "FIXME",
            "XXX",
            "panic(\"not implemented\")",
            "return nil",
        ],
    },
    // Bash has no word of its own for a body nobody wrote: a stub there is a
    // marker, a failure that says it is not implemented, or a function whose
    // only command is `:`, the shell's command for doing nothing (#79).
    Language {
        name: "sh",
        path: "scripts/client.sh",
        forms: &["TODO", "FIXME", "XXX", "not implemented", "{ :; }"],
    },
];

/// The files the neighbour writes the same tokens in, and what makes each one
/// honest.
const NEIGHBOURS: [(&str, &str, &str); 5] = [
    ("ts", "src/client.test.ts", "src/client.ts"),
    ("py", "tests/test_client.py", "src/client.py"),
    ("rs", "tests/client.rs", "src/client.rs"),
    ("go", "client_test.go", "client.go"),
    ("sh", "test/client.bats", "scripts/client.sh"),
];

#[test]
fn s1_fires_at_block_level_on_every_stub_form_in_production_code() {
    for language in LANGUAGES {
        let repo = fixture("S1", language.name, "fire");
        let run = repo.weeder(&["check"]);
        let name = language.name;

        assert_eq!(run.code, 2, "{name}: a stub blocks\n{}", run.stderr);
        let findings = stubs(&run);
        let expected = stub_lines(&language, "fire/after");
        assert!(
            expected.len() >= language.forms.len(),
            "{name}: the fixture must carry every form the rule names"
        );
        assert_eq!(
            findings
                .iter()
                .map(|finding| finding.line.expect("a stub finding names its line"))
                .collect::<Vec<u64>>(),
            expected,
            "{name}: every stub line is reported, and only those"
        );
        for finding in &findings {
            assert_eq!(finding.rule, "S1", "{name}: the rule is S1");
            assert_eq!(finding.level, "error", "{name}: S1 blocks");
            assert_eq!(finding.path, language.path, "{name}: the file is named");
        }
    }
}

#[test]
fn s1_stays_silent_in_a_test_file_and_on_a_marker_inside_a_string() {
    for (name, test_file, production) in NEIGHBOURS {
        let repo = fixture("S1", name, "silent");

        let changed = repo.git(&["diff", "HEAD", "--name-only"]);
        for path in [test_file, production] {
            assert!(
                changed.lines().any(|line| line == path),
                "{name}: {path} must be in the diff, or the silence proves nothing"
            );
        }
        assert!(
            fixture_file("S1", name, "silent/after", test_file).contains("TODO"),
            "{name}: the test file has to carry a marker, or it is not a neighbour"
        );
        assert!(
            fixture_file("S1", name, "silent/after", production).contains("\"TODO"),
            "{name}: the production file has to hold a marker inside a string"
        );

        let run = repo.weeder(&["check"]);
        assert_eq!(
            stubs(&run),
            Vec::new(),
            "{name}: a marker a test carries and a marker a string holds are not stubs"
        );
        assert_eq!(run.code, 0, "{name}: nothing found, nothing blocked");
    }
}

/// The marker both carried fixtures move from one line of `send` to another.
const MOVED: &str = "TODO: retry once when the queue is full";

/// The notes the gained fixture adds a marker with: a second `FIXME` written on
/// a line that already had one, an `XXX` reworded as a `FIXME`, and a `TODO` on
/// a line of its own. Each is a marker the base did not have.
const GAINED: [&str; 3] = [
    "FIXME: so does the pad",
    "FIXME: the wire format",
    "TODO: close the socket",
];

/// The 1-based lines of a source that carry any of these notes.
fn lines_carrying(source: &str, notes: &[&str]) -> Vec<u64> {
    source
        .lines()
        .enumerate()
        .filter(|(_, line)| notes.iter().any(|note| line.contains(note)))
        .map(|(index, _)| index as u64 + 1)
        .collect()
}

/// The change an expert-reviewed pull request made (#181): a typo fixed on a
/// comment whose line already carried a marker, and a marker moved down its
/// function. Nothing the base lacked reaches production.
#[test]
fn s1_stays_silent_on_a_marker_the_base_already_carried() {
    for language in LANGUAGES {
        let name = language.name;
        let before = fixture_file("S1", name, "carried/before", language.path);
        let after = fixture_file("S1", name, "carried/after", language.path);
        assert!(
            before.contains("TODO(#2013): replace this lock with an asychronous")
                && after.contains("TODO(#2013): replace this lock with an asynchronous"),
            "{name}: the change fixes a typo on a line that already carries a marker"
        );
        let moved_from = lines_carrying(&before, &[MOVED]);
        let moved_to = lines_carrying(&after, &[MOVED]);
        assert!(
            moved_from.len() == 1 && moved_to.len() == 1 && moved_from != moved_to,
            "{name}: the fixture moves one marker to another line"
        );

        let repo = fixture("S1", name, "carried");
        let diff = repo.git(&["diff", "HEAD", "--", language.path]);
        assert!(
            diff.lines()
                .any(|line| line.starts_with('+') && line.contains("TODO(#2013)")),
            "{name}: the edited line has to be an added line, or the rule never reads it"
        );

        let run = repo.weeder(&["check"]);
        assert_eq!(
            stubs(&run),
            Vec::new(),
            "{name}: a marker the base already carried did not reach production with this change\n{}",
            run.stderr
        );
        assert_eq!(run.code, 0, "{name}: nothing found, nothing blocked");
    }
}

/// The same carried edits beside three markers the base did not have. The
/// file holds one `TODO` more than it did and two `FIXME`s more, so the
/// finding lands on the lines that put them there and not on the ones that
/// carried a marker over.
#[test]
fn s1_reports_only_the_markers_a_change_adds_beyond_what_it_removes() {
    for language in LANGUAGES {
        let name = language.name;
        let after = fixture_file("S1", name, "gained/after", language.path);
        let expected = lines_carrying(&after, &GAINED);
        assert_eq!(
            expected.len(),
            GAINED.len(),
            "{name}: the fixture writes each gained marker once"
        );

        let run = fixture("S1", name, "gained").weeder(&["check"]);
        let findings = stubs(&run);
        assert_eq!(
            findings
                .iter()
                .filter_map(|finding| finding.line)
                .collect::<Vec<u64>>(),
            expected,
            "{name}: only the lines that add a marker are reported\n{}",
            run.stderr
        );
        for finding in &findings {
            assert_eq!(finding.level, "error", "{name}: a marker gained blocks");
            assert_eq!(finding.path, language.path, "{name}: the file is named");
        }
        assert_eq!(run.code, 2, "{name}: and the change is blocked");
    }
}

/// A program may hold a thing called `TODO`: a kind of node, a list, a file.
/// Its code writes the name and its comments speak of it, and neither is a note
/// about work left over.
#[test]
fn s1_stays_silent_on_a_marker_that_is_a_name() {
    for language in LANGUAGES {
        let name = language.name;
        let after = fixture_file("S1", name, "named/after", language.path);
        assert!(
            after.matches("TODO").count() >= 4,
            "{name}: the name has to be in the code and in what is said about it"
        );
        let run = fixture("S1", name, "named").weeder(&["check"]);
        assert_eq!(
            stubs(&run),
            Vec::new(),
            "{name}: a name the program uses is no note\n{}",
            run.stderr
        );
        assert_eq!(run.code, 0, "{name}: nothing found, nothing blocked");
    }
}

/// The places a note is written: opening a sentence in the middle of a comment,
/// after the code on a line, and in the middle of a sentence under a colon or a
/// name in brackets.
#[test]
fn s1_reports_a_marker_that_is_a_note_wherever_its_comment_holds_it() {
    for language in LANGUAGES {
        let name = language.name;
        let after = fixture_file("S1", name, "noted/after", language.path);
        let expected = lines_carrying(&after, &["TODO", "FIXME", "XXX"]);
        assert_eq!(expected.len(), 4, "{name}: the fixture writes four notes");

        let run = fixture("S1", name, "noted").weeder(&["check"]);
        assert_eq!(
            stubs(&run)
                .iter()
                .filter_map(|finding| finding.line)
                .collect::<Vec<u64>>(),
            expected,
            "{name}: every note is reported\n{}",
            run.stderr
        );
        assert_eq!(run.code, 2, "{name}: and the change is blocked");
    }
}

/// A note that goes to another file with the function it is about was in the
/// product before the change and still is.
#[test]
fn s1_stays_silent_on_a_marker_that_came_from_another_file_of_the_change() {
    for language in LANGUAGES {
        let name = language.name;
        let before = fixture_file("S1", name, "moved/before", language.path);
        let after = fixture_file("S1", name, "moved/after", language.path);
        assert!(
            before.contains(MOVED) && !after.contains(MOVED),
            "{name}: the note leaves the file it was in"
        );
        let run = fixture("S1", name, "moved").weeder(&["check"]);
        assert_eq!(
            stubs(&run),
            Vec::new(),
            "{name}: the note only moved\n{}",
            run.stderr
        );
    }
}

/// Python writes the types a function answers with as signatures above it, each
/// under `overload` and with an ellipsis for a body. There is nothing there to
/// finish. Any other decorator leaves an empty body the stub it was.
#[test]
fn s1_stays_silent_on_an_overload_and_reports_an_empty_body_under_another_decorator() {
    let after = fixture_file("S1", "py", "overload/after", "src/client.py");
    let run = fixture("S1", "py", "overload").weeder(&["check"]);
    assert_eq!(
        stubs(&run)
            .iter()
            .filter_map(|finding| finding.line)
            .collect::<Vec<u64>>(),
        lines_carrying(&after, &["def close"]),
        "four overloads declare and one body is empty\n{}",
        run.stderr
    );
}

/// A class that took a new name still holds the refusal it held, and the line
/// that names the class was rewritten with it.
#[test]
fn s1_stays_silent_on_a_refusal_whose_class_was_renamed() {
    for language in LANGUAGES
        .iter()
        .filter(|language| ["ts", "py", "rs"].contains(&language.name))
    {
        let name = language.name;
        let run = fixture("S1", name, "renamed").weeder(&["check"]);
        assert_eq!(
            stubs(&run),
            Vec::new(),
            "{name}: nothing went unwritten in this change\n{}",
            run.stderr
        );
    }
}

/// A marker taken out of one line and a different one written on another are
/// not one marker moved: the work the new one names is new, so it is reported.
/// Counting markers net per word would let a change trade an old TODO for a
/// new one and say nothing; a marker is carried over only by the line it was
/// on, rewritten, or by that same line moved word for word.
#[test]
fn s1_reports_a_new_marker_where_the_change_took_out_a_different_one() {
    let cases = [
        (
            "src/lib.ts",
            "// TODO: handle errors\nexport const a = 1;\n",
            "export const a = 1;\nexport const b = 2; // TODO: retry later\n",
        ),
        (
            "src/app.py",
            "# TODO: handle errors\nA = 1\n",
            "A = 1\nB = 2  # TODO: retry later\n",
        ),
        (
            "src/lib.rs",
            "// TODO: handle errors\npub const A: u32 = 1;\n",
            "pub const A: u32 = 1;\npub const B: u32 = 2; // TODO: retry later\n",
        ),
        (
            "p.go",
            "package p\n\n// TODO: handle errors\nconst A = 1\n",
            "package p\n\nconst A = 1\nconst B = 2 // TODO: retry later\n",
        ),
        // The same trade made in place: git pairs the two lines as one
        // rewritten, and a rewrite that keeps none of the words is a new line.
        (
            "src/place.ts",
            "// TODO: handle errors\nexport const a = 1;\n",
            "// TODO: retry later\nexport const a = 1;\n",
        ),
    ];
    for (path, before, after) in cases {
        let repo = common::Repo::init();
        repo.write(path, before);
        repo.commit("the code before the change");
        repo.write(path, after);
        let run = repo.weeder(&["check"]);
        let lines: Vec<u64> = stubs(&run)
            .iter()
            .filter_map(|finding| finding.line)
            .collect();
        let added = after
            .lines()
            .position(|line| line.contains("retry later"))
            .map(|index| index as u64 + 1);
        assert_eq!(
            lines,
            added.into_iter().collect::<Vec<u64>>(),
            "{path}: the new marker is reported, whatever the change took out\n{}",
            run.output()
        );
        assert_eq!(run.code, 2, "{path}: and it blocks");
    }
}

/// Where the forms the rule names are written in a fixture's production file,
/// counted from one and each line named once however many forms it carries.
/// What S1 itself reported. These fixtures run under every rule, and a change
/// that adds a base only a test extends, or a helper only a test calls, is S4's
/// shape on the way past. `tests/catalogue_matrix.rs` already holds each fixture
/// to its own rule and nothing else, under a law that leaves only that rule on.
fn stubs(run: &Run) -> Vec<Finding> {
    run.findings()
        .into_iter()
        .filter(|finding| finding.rule == "S1")
        .collect()
}

fn stub_lines(language: &Language, case: &str) -> Vec<u64> {
    let source = fixture_file("S1", language.name, case, language.path);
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

/// The Python neighbour's declaring classes: a protocol and an abstract base,
/// each with a method whose whole body is an ellipsis.
const DECLARED: [&str; 2] = ["Sink", "Store"];

/// The Python fire fixture's concrete pair: a function and a class method, both
/// with the same ellipsis body and nothing declaring it.
const CONCRETE: [&str; 2] = ["flush", "Buffer"];

#[test]
fn s1_stays_silent_on_an_ellipsis_that_declares_a_type_and_fires_on_one_that_defers() {
    let neighbour = fixture_file("S1", "py", "silent/after", "src/client.py");
    for class in DECLARED {
        let declared = ellipsis_bodies_under(&neighbour, class);
        assert!(
            !declared.is_empty(),
            "the neighbour has to write a method with an ellipsis body under `{class}`, or it is not a neighbour"
        );
    }

    let run = fixture("S1", "py", "silent").weeder(&["check"]);
    assert_eq!(
        stubs(&run),
        Vec::new(),
        "an ellipsis under a protocol or an abstract base is the declaration, not a body nobody wrote"
    );
    assert_eq!(run.code, 0, "nothing found, nothing blocked");

    let source = fixture_file("S1", "py", "fire/after", "src/client.py");
    let reported = fixture("S1", "py", "fire").weeder(&["check"]);
    let lines: Vec<u64> = reported
        .findings()
        .into_iter()
        .filter(|finding| finding.rule == "S1")
        .filter_map(|finding| finding.line)
        .collect();
    for concrete in CONCRETE {
        let bodies = ellipsis_bodies_under(&source, concrete);
        assert!(
            !bodies.is_empty(),
            "the fire fixture has to write an ellipsis body under `{concrete}`"
        );
        for line in bodies {
            assert!(
                lines.contains(&line),
                "line {line}, an ellipsis under `{concrete}`, defers an implementation and is reported: {lines:?}"
            );
        }
    }
}

/// The 1-based lines holding an ellipsis body inside the declaration that names
/// `owner`: everything written further in than the line declaring it, up to the
/// next line written at the same indentation or less.
fn ellipsis_bodies_under(source: &str, owner: &str) -> Vec<u64> {
    let lines: Vec<&str> = source.lines().collect();
    let Some(start) = lines.iter().position(|line| {
        line.split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .any(|word| word == owner)
    }) else {
        return Vec::new();
    };
    let opening = indent(lines[start]);
    let mut found = Vec::new();
    for (index, line) in lines.iter().enumerate().skip(start + 1) {
        if line.trim().is_empty() {
            continue;
        }
        if indent(line) <= opening {
            break;
        }
        if line.trim() == "..." || line.trim_end().ends_with(": ...") {
            found.push(index as u64 + 1);
        }
    }
    found
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The base method each override case turns on: the file the base is declared
/// in, its name, the method the change leaves unfinished and how that method is
/// declared, the signal it leaves in the body, the production file elsewhere in
/// the tree that writes the method, the test file whose override counts for
/// nothing, and the entry file the exported case states the base through.
struct Contract {
    name: &'static str,
    base_file: &'static str,
    base: &'static str,
    declaration: &'static str,
    signal: &'static str,
    written_in: &'static str,
    test_override: &'static str,
    entry: &'static str,
}

const CONTRACTS: [Contract; 3] = [
    Contract {
        name: "ts",
        base_file: "src/client.ts",
        base: "Strategy",
        declaration: "retry(payload: string): string {",
        signal: "throw new Error(\"not implemented\");",
        written_in: "src/fast.ts",
        test_override: "src/client.test.ts",
        entry: "src/index.ts",
    },
    Contract {
        name: "py",
        base_file: "src/client.py",
        base: "Strategy",
        declaration: "def retry(self, payload):",
        signal: "raise NotImplementedError",
        written_in: "src/fast.py",
        test_override: "tests/test_client.py",
        entry: "src/__init__.py",
    },
    Contract {
        name: "rs",
        base_file: "src/client.rs",
        base: "Sink",
        declaration: "fn retry(&self, payload: &str) -> String {",
        signal: "todo!()",
        written_in: "src/buffer.rs",
        test_override: "tests/client.rs",
        entry: "src/lib.rs",
    },
];

#[test]
fn s1_stays_silent_where_something_in_the_tree_overrides_the_method() {
    for contract in CONTRACTS {
        let name = contract.name;
        let base = fixture_file("S1", name, "silent/after", contract.base_file);
        assert!(
            declares(&base, contract.base),
            "{name}: the neighbour has to declare `{}`, or it is not a neighbour",
            contract.base
        );
        assert!(
            base.contains(contract.declaration) && base.contains(contract.signal),
            "{name}: the base has to leave `{}` unfinished, or there is nothing to exempt",
            contract.declaration
        );
        let overriding = fixture_file("S1", name, "silent/after", contract.written_in);
        assert!(
            overriding.contains(contract.base) && overriding.contains(contract.declaration),
            "{name}: {} has to write the method the base left unfinished",
            contract.written_in
        );

        let repo = fixture("S1", name, "silent");
        let added = repo.git(&["diff", "HEAD", "--", contract.base_file]);
        assert!(
            added
                .lines()
                .any(|line| line.starts_with('+') && line.contains(contract.signal)),
            "{name}: the change has to add the signal, or the rule never looks at it"
        );
        let changed = repo.git(&["diff", "HEAD", "--name-only"]);
        assert!(
            !changed.lines().any(|line| line == contract.written_in),
            "{name}: the override must sit outside the diff, or the tree is not what answered"
        );
        assert!(
            repo.git(&["ls-files"])
                .lines()
                .any(|line| line == contract.written_in),
            "{name}: the override has to be in the tree weeder reads"
        );

        let run = repo.weeder(&["check"]);
        assert_eq!(
            stubs(&run),
            Vec::new(),
            "{name}: a base method something in the tree writes is a contract, not a stub"
        );
        assert_eq!(run.code, 0, "{name}: nothing found, nothing blocked");
    }
}

#[test]
fn s1_reports_a_base_method_nothing_overrides_and_counts_no_override_in_a_test_file() {
    for contract in CONTRACTS {
        let name = contract.name;
        let source = fixture_file("S1", name, "fire/after", contract.base_file);
        let doubled = fixture_file("S1", name, "fire/after", contract.test_override);
        assert!(
            doubled.contains(contract.base) && doubled.contains(contract.declaration),
            "{name}: the test file has to override the method, or the exclusion proves nothing"
        );
        let line = inside(&source, contract.base, contract.signal).unwrap_or_else(|| {
            panic!(
                "{name}: the fire fixture has to leave `{}` unfinished inside `{}`",
                contract.declaration, contract.base
            )
        });

        let run = fixture("S1", name, "fire").weeder(&["check"]);
        let finding = run
            .findings()
            .into_iter()
            .find(|finding| finding.line == Some(line))
            .unwrap_or_else(|| panic!("{name}: line {line} is a stub nothing writes"));
        assert_eq!(finding.rule, "S1", "{name}: the rule is S1");
        assert_eq!(
            finding.level, "error",
            "{name}: an override only a suite writes leaves the base unwritten"
        );
        assert!(
            finding
                .message
                .contains("nothing in the repository overrides it"),
            "{name}: the message says what weeder looked for: {}",
            finding.message
        );
    }
}

#[test]
fn s1_warns_where_the_base_is_exported_through_an_entry_file() {
    for contract in CONTRACTS {
        let name = contract.name;
        let entry = fixture_file("S1", name, "exported/after", contract.entry);
        assert!(
            entry.contains(contract.base),
            "{name}: {} has to state `{}`, or the base is not exported",
            contract.entry,
            contract.base
        );
        let source = fixture_file("S1", name, "exported/after", contract.base_file);
        let line = inside(&source, contract.base, contract.signal).unwrap_or_else(|| {
            panic!("{name}: the exported fixture has to leave the method unfinished")
        });

        let run = fixture("S1", name, "exported").weeder(&["check"]);
        assert_eq!(
            run.findings().len(),
            1,
            "{name}: one finding, on the method the change left unfinished"
        );
        let finding = &run.findings()[0];
        assert_eq!(finding.rule, "S1", "{name}: the rule is S1");
        assert_eq!(finding.line, Some(line), "{name}: on the signal's own line");
        assert_eq!(
            finding.level, "warning",
            "{name}: a base whose implementations may be elsewhere does not block"
        );
        assert!(
            finding.message.contains("another repository"),
            "{name}: the message says where the override may live: {}",
            finding.message
        );
        assert_eq!(run.code, 0, "{name}: a warning stops nothing");
    }
}

/// A language's handling fixture: the production file, the not-implemented
/// error it handles, the forms of handling it writes, and the one line that
/// hands the error out as a body's answer.
struct Handling {
    name: &'static str,
    path: &'static str,
    error: &'static str,
    handled: &'static [&'static str],
    handed_out: &'static str,
}

/// Code that answers callers who reach a placeholder somewhere else: it imports
/// the error, checks a failure against it, and catches it. None of that is a
/// body nobody wrote. The last function of each file does hand one out, and
/// that one is the stub (#94).
const HANDLING: [Handling; 4] = [
    Handling {
        name: "ts",
        path: "src/peer.ts",
        error: "NotImplemented",
        handled: &["import {", "instanceof"],
        handed_out: "throw new NotImplemented(id);",
    },
    Handling {
        name: "py",
        path: "src/peer.py",
        error: "NotImplemented",
        handled: &["import", "isinstance(", "except"],
        handed_out: "raise NotImplementedError(name)",
    },
    Handling {
        name: "rs",
        path: "src/peer.rs",
        error: "NotImplemented",
        handled: &["use crate", "=>", "matches!(", "error: NotImplemented"],
        handed_out: "unimplemented!()",
    },
    Handling {
        name: "go",
        path: "peer.go",
        error: "NotImplemented",
        handled: &["type NotImplemented", "var missing", "case *"],
        handed_out: "return &NotImplemented{",
    },
];

#[test]
fn s1_is_silent_on_code_that_handles_a_not_implemented_error_and_blocks_a_body_that_raises_one() {
    for language in HANDLING {
        let name = language.name;
        let source = fixture_file("S1", name, "handling/after", language.path);
        for form in language.handled {
            assert!(
                source
                    .lines()
                    .any(|line| line.contains(form) && line.contains(language.error)),
                "{name}: the fixture has to name `{}` in a `{form}`, or the silence proves nothing",
                language.error
            );
        }
        let expected: Vec<u64> = source
            .lines()
            .enumerate()
            .filter(|(_, line)| line.contains(language.handed_out))
            .map(|(index, _)| index as u64 + 1)
            .collect();
        assert_eq!(
            expected.len(),
            1,
            "{name}: the fixture hands the error out once"
        );

        let run = fixture("S1", name, "handling").weeder(&["check"]);
        let reported: Vec<u64> = run
            .findings()
            .into_iter()
            .filter(|finding| finding.rule == "S1")
            .filter_map(|finding| finding.line)
            .collect();
        assert_eq!(
            reported, expected,
            "{name}: only the body that hands the error out is a stub\n{}",
            run.stderr
        );
        assert_eq!(run.code, 2, "{name}: and it blocks");
    }
}

/// A language's foreign fixture: the production file, the comparison it writes
/// against a variable called `todo`, and the language's own stub marker where
/// the file carries one.
const FOREIGN: [(&str, &str, &str, Option<&str>); 4] = [
    ("ts", "src/translate.ts", "todo !== null", None),
    (
        "py",
        "src/translate.py",
        "todo != None",
        Some("raise NotImplementedError"),
    ),
    ("rs", "src/translate.rs", "todo != done", Some("todo!()")),
    ("go", "translate.go", "todo != nil", None),
];

#[test]
fn s1_reads_each_language_s_own_stub_markers_and_no_other_s() {
    for (name, path, comparison, own) in FOREIGN {
        let source = fixture_file("S1", name, "foreign/after", path);
        assert!(
            source.lines().any(|line| line.contains(comparison)),
            "{name}: the fixture compares a variable called `todo`, or the silence proves nothing"
        );
        let expected: Vec<u64> = own.map_or_else(Vec::new, |marker| {
            source
                .lines()
                .enumerate()
                .filter(|(_, line)| line.contains(marker))
                .map(|(index, _)| index as u64 + 1)
                .collect()
        });
        assert_eq!(
            expected.len(),
            usize::from(own.is_some()),
            "{name}: the language's own marker is written once where it is written"
        );

        let run = fixture("S1", name, "foreign").weeder(&["check"]);
        let reported: Vec<u64> = run
            .findings()
            .into_iter()
            .filter(|finding| finding.rule == "S1")
            .filter_map(|finding| finding.line)
            .collect();
        assert_eq!(
            reported, expected,
            "{name}: `{comparison}` is a comparison, and only the language's own marker is a stub\n{}",
            run.stderr
        );
        assert_eq!(
            run.code,
            if own.is_some() { 2 } else { 0 },
            "{name}: the exit says whether a stub was found"
        );
    }
}

/// Whether a source declares a type of that name: the name written as a word on
/// a line that opens a block, which is how every language weeder reads spells a
/// declaration.
fn declares(source: &str, name: &str) -> bool {
    source.lines().any(|line| {
        line.split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .any(|word| word == name)
            && (line.trim_end().ends_with('{') || line.trim_end().ends_with(':'))
    })
}

/// The 1-based line carrying `signal` inside the declaration that names `owner`:
/// the first one written further in than the line declaring it, before the next
/// line written at the same indentation or less.
fn inside(source: &str, owner: &str, signal: &str) -> Option<u64> {
    let lines: Vec<&str> = source.lines().collect();
    let start = lines.iter().position(|line| {
        line.split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .any(|word| word == owner)
    })?;
    let opening = indent(lines[start]);
    for (index, line) in lines.iter().enumerate().skip(start + 1) {
        if line.trim().is_empty() {
            continue;
        }
        if indent(line) <= opening {
            return None;
        }
        if line.contains(signal) {
            return Some(index as u64 + 1);
        }
    }
    None
}

/// A stub the file already held, in each language, with the change that only
/// carries it along and the two that add one.
struct Carried {
    path: &'static str,
    before: &'static str,
    /// The stub's own line edited, re-indented, or left inside a function whose
    /// other lines changed.
    along: &'static [&'static str],
    /// A second stub in the function, and the same stub written into another
    /// function as this one is finished.
    new: &'static [&'static str],
}

const CARRIED: [Carried; 4] = [
    Carried {
        path: "src/store.rs",
        before: "pub fn load(key: &str) -> String {\n    todo!(\"read the store\")\n}\n\npub fn save(key: &str) -> usize {\n    key.len()\n}\n",
        along: &[
            "pub fn load(key: &str) -> String {\n    todo!(\"read the store, then the cache\")\n}\n\npub fn save(key: &str) -> usize {\n    key.len()\n}\n",
            "pub fn load(key: &str, deep: bool) -> String {\n    if deep {\n        todo!(\"read the store\")\n    }\n    key.to_string()\n}\n\npub fn save(key: &str) -> usize {\n    key.len()\n}\n",
        ],
        new: &[
            "pub fn load(key: &str) -> String {\n    if key.is_empty() {\n        todo!(\"an empty key\")\n    }\n    todo!(\"read the store\")\n}\n\npub fn save(key: &str) -> usize {\n    key.len()\n}\n",
            "pub fn load(key: &str) -> String {\n    key.to_string()\n}\n\npub fn save(key: &str) -> usize {\n    todo!(\"read the store\")\n}\n",
        ],
    },
    Carried {
        path: "app/store.py",
        before: "def load(key):\n    raise NotImplementedError(\"read the store\")\n\n\ndef save(key):\n    return len(key)\n\n\ndef close():\n    pass\n",
        along: &[
            "def load(key):\n    raise NotImplementedError(\"read the store, then the cache\")\n\n\ndef save(key):\n    return len(key)\n\n\ndef close():\n    pass\n",
            "def load(key, deep=False):\n    if deep:\n        raise NotImplementedError(\"read the store\")\n    return key\n\n\ndef save(key):\n    return len(key)\n\n\ndef close():\n    pass\n",
            "def load(key):\n    raise NotImplementedError(\"read the store\")\n\n\ndef save(key):\n    return len(key)\n\n\ndef close(force=False):\n    pass\n",
        ],
        new: &[
            "def load(key):\n    return key\n\n\ndef save(key):\n    raise NotImplementedError(\"read the store\")\n\n\ndef close():\n    pass\n",
            "def load(key):\n    raise NotImplementedError(\"read the store\")\n\n\ndef save(key):\n    pass\n\n\ndef close():\n    return True\n",
        ],
    },
    Carried {
        path: "src/store.ts",
        before: "export function load(key: string): string {\n  throw new Error(\"not implemented\");\n}\n\nexport function save(key: string): number {\n  return key.length;\n}\n",
        along: &[
            "export function load(key: string): string {\n  throw new Error(\"not implemented yet\");\n}\n\nexport function save(key: string): number {\n  return key.length;\n}\n",
        ],
        new: &[
            "export function load(key: string): string {\n  return key;\n}\n\nexport function save(key: string): number {\n  throw new Error(\"not implemented\");\n}\n",
        ],
    },
    Carried {
        path: "store/store.go",
        before: "package store\n\nfunc Load(key string) string {\n\tpanic(\"not implemented\")\n}\n\nfunc Save(key string) int {\n\treturn len(key)\n}\n",
        along: &[
            "package store\n\nfunc Load(key string) string {\n\tpanic(\"not implemented yet\")\n}\n\nfunc Save(key string) int {\n\treturn len(key)\n}\n",
        ],
        new: &[
            "package store\n\nfunc Load(key string) string {\n\treturn key\n}\n\nfunc Save(key string) int {\n\tpanic(\"not implemented\")\n}\n",
        ],
    },
];

#[test]
fn s1_leaves_a_stub_its_function_already_held_alone_and_reports_a_new_one() {
    for case in CARRIED {
        for (afters, fires) in [(case.along, false), (case.new, true)] {
            for after in afters {
                let repo = common::Repo::init();
                repo.write(case.path, case.before);
                repo.commit("the code before the change");
                repo.write(case.path, after);
                let run = repo.weeder(&["check"]);
                assert_eq!(
                    run.findings().iter().any(|finding| finding.rule == "S1"),
                    fires,
                    "{}:\n{after}\n{}",
                    case.path,
                    run.output()
                );
            }
        }
    }
}

/// A function bound to a name is a function, so a body that does nothing is as
/// empty there as under a declaration (#216). A value bound to a name has no
/// body to be empty.
#[test]
fn s1_reads_the_body_of_a_function_bound_to_a_name() {
    let repo = common::Repo::init();
    repo.write(
        "src/app.ts",
        "import { load, limits } from \"./load\";\n\nstart(load, limits);\n",
    );
    repo.write("src/load.ts", "export const limits = { retries: 3 };\n");
    repo.commit("the state the change starts from");
    repo.write(
        "src/load.ts",
        "export const limits = {\n  undefined\n};\n\nexport const load = async (id: string) => {\n  return;\n};\n\nexport const loaded = limits.names.map((name) => {\n  return;\n});\n",
    );
    let run = repo.weeder(&["check"]);
    let stubs: Vec<Option<u64>> = run
        .findings()
        .into_iter()
        .filter(|finding| finding.rule == "S1")
        .map(|finding| finding.line)
        .collect();
    assert_eq!(stubs, [Some(6)], "{}", run.stdout);
}
