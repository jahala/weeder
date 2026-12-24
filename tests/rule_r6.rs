//! R6, a text file already holds a control character (#149).
//!
//! G3 names the change that brings one in. Each fixture here is a tree that
//! arrived with a NUL already committed, in a string where an escape was meant,
//! and nothing about it is changing. Its neighbour writes the escape.

mod common;

use common::{fixture, Finding, Repo};

const LANGUAGES: [(&str, &str, u64); 4] = [
    ("ts", "src/casting.ts", 2),
    ("py", "src/casting.py", 2),
    ("rs", "src/casting.rs", 2),
    ("go", "casting.go", 4),
];

#[test]
fn r6_names_a_nul_the_tree_already_holds() {
    for (name, path, line) in LANGUAGES {
        let findings = reported(&fixture("R6", name, "fire"));
        assert_eq!(
            findings.len(),
            1,
            "{name}: one file holds one: {findings:#?}"
        );
        let finding = &findings[0];
        assert_eq!(finding.path, path, "{name}");
        assert_eq!(finding.line, Some(line), "{name}: the line it stands on");
        assert_eq!(finding.level, "warning", "{name}: a scan never blocks");
        assert!(
            finding.message.contains("U+0000 (null)")
                && finding.message.contains("Binary files differ"),
            "{name}: it names the character and what it costs: {}",
            finding.message
        );
    }
}

#[test]
fn r6_stays_silent_on_an_escape_and_on_the_characters_text_is_made_of() {
    for (name, _, _) in LANGUAGES {
        assert_eq!(
            reported(&fixture("R6", name, "silent")),
            Vec::new(),
            "{name}"
        );
    }
    let repo = Repo::init();
    repo.write("notes.txt", "one\ttwo\r\nthree\n");
    repo.commit("a file with a tab and a carriage return");
    assert_eq!(reported(&repo), Vec::new());
}

#[test]
fn r6_names_a_character_once_for_a_file_however_many_lines_hold_it() {
    let repo = Repo::init();
    repo.write(
        "session.txt",
        "plain\n\u{1b}[1mbold\u{1b}[0m\n\u{1b}[2mfaint\u{1b}[0m\n\u{0c}\n",
    );
    repo.commit("a recorded terminal session");
    let findings = reported(&repo);
    let at: Vec<Option<u64>> = findings.iter().map(|finding| finding.line).collect();
    assert_eq!(at, vec![Some(2), Some(4)], "{findings:#?}");
    assert!(
        findings[0]
            .message
            .contains("U+001B (escape), on 2 lines, this one first"),
        "{}",
        findings[0].message
    );
    assert!(
        findings[1]
            .message
            .contains("U+000C (form feed), on this line"),
        "{}",
        findings[1].message
    );
}

fn reported(repo: &Repo) -> Vec<Finding> {
    let run = repo.weeder(&["scan", "--rules", "R6", "--format", "sarif"]);
    assert_eq!(run.code, 0, "a scan never blocks: {}", run.stderr);
    run.findings()
}
