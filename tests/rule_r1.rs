//! R1, the docs cite something that no longer exists.
//!
//! Four things a document can cite and four authorities that answer for them:
//! the tree for a path, the command's own help for a subcommand and for a flag,
//! and the code for a symbol. Each fixture is a repository whose documentation
//! is true about three of them and wrong about one, so a green run here means
//! weeder found that one rather than that it complained about everything.
//!
//! The command fixtures cite `weeder` itself, and the binary under test is put on
//! PATH in front of everything else, so the help R1 reads is the help this
//! build prints.
//!
//! A citation carries more than a path. The line a document points at is part of
//! what it claims, so a path that resolves is still wrong when the line it names
//! is past the end of the file, and R1 says how long the file is. And a bare name
//! is only as strong as what stands next to it: a paragraph that pins a name to a
//! file or a directory is making a claim about that place, and R1 answers it at
//! warning level naming the place; a name with nothing anchoring it is answered
//! against the whole tree and reported as a note, because prose is full of words
//! that are nobody's symbol.

mod common;

use common::{fixture, fixture_file, path_with_weeder, Finding};

/// R1's findings on a fixture, with weeder on PATH so a cited command resolves.
/// A fixture that excludes a path also draws the note counting the files no
/// rule read, which is the scan face's to say and not R1's, so it is left out.
fn findings(lang: &str, case: &str) -> Vec<Finding> {
    let repo = fixture("R1", lang, case);
    let run = repo.weeder_with(
        &["scan", "--rules", "R1", "--format", "sarif"],
        &[("PATH", &path_with_weeder())],
    );
    assert_eq!(
        run.code, 0,
        "a scan never blocks, and R1/{lang}/{case} left with {}: {}",
        run.code, run.stderr
    );
    run.findings()
        .into_iter()
        .filter(|finding| finding.rule != "EXCLUDED")
        .collect()
}

/// The one finding a fire fixture is built to produce.
fn only(lang: &str) -> Finding {
    let found = findings(lang, "fire");
    assert_eq!(
        found.len(),
        1,
        "R1/{lang}/fire should report the one citation that is wrong, and reported: {found:#?}"
    );
    let finding = found.into_iter().next().expect("one finding");
    assert_eq!(finding.rule, "R1");
    assert!(
        finding.level == "warning" || finding.level == "note",
        "a scan finding never blocks, and this one is a {}",
        finding.level
    );
    assert_eq!(finding.path, "README.md");
    finding
}

/// The finding of a fire fixture whose message names a citation.
fn about(found: &[Finding], cited: &str) -> Finding {
    found
        .iter()
        .find(|finding| finding.message.contains(cited))
        .unwrap_or_else(|| panic!("no finding named `{cited}`: {found:#?}"))
        .clone()
}

/// How many lines a fixture's file carries, counted from the fixture itself so
/// the expectation moves when the file does.
fn lines_of(lang: &str, case: &str, path: &str) -> usize {
    fixture_file("R1", lang, case, &format!("before/{path}"))
        .lines()
        .count()
}

#[test]
fn a_cited_path_the_tree_no_longer_holds_is_reported() {
    let finding = only("paths");
    assert_eq!(finding.level, "warning");
    assert!(
        finding.message.contains("docs/parser.md"),
        "the finding should name the path that is gone: {}",
        finding.message
    );
}

#[test]
fn a_cited_subcommand_the_command_no_longer_offers_is_reported() {
    let finding = only("commands");
    assert_eq!(finding.level, "warning");
    assert!(
        finding.message.contains("prune"),
        "the finding should name the subcommand that is gone: {}",
        finding.message
    );
}

#[test]
fn a_cited_flag_the_command_no_longer_prints_is_reported() {
    let finding = only("flags");
    assert_eq!(finding.level, "warning");
    assert!(
        finding.message.contains("--deep"),
        "the finding should name the flag that is gone: {}",
        finding.message
    );
}

#[test]
fn a_cited_symbol_the_code_no_longer_declares_is_reported() {
    let finding = only("symbols");
    assert!(
        finding.message.contains("renderOutput"),
        "the finding should name the symbol that is gone: {}",
        finding.message
    );
    assert_eq!(
        finding.level, "note",
        "nothing in that paragraph pins the name to a file, so it is the quiet half: {}",
        finding.message
    );
}

#[test]
fn a_cited_line_past_the_end_of_a_file_that_resolves_is_reported() {
    let finding = only("lines");
    assert_eq!(finding.level, "warning");
    assert!(
        finding.message.contains("src/parser.ts:40"),
        "the citation keeps the line it carries: {}",
        finding.message
    );
    let count = lines_of("lines", "fire", "src/parser.ts");
    assert!(
        finding.message.contains(&format!("{count} lines")),
        "the finding should say how long the file is, and it is {count} lines: {}",
        finding.message
    );
}

#[test]
fn a_name_the_paragraph_pins_to_a_file_is_a_warning_that_names_the_file() {
    let found = findings("anchors", "fire");
    assert_eq!(
        found.len(),
        2,
        "one anchored name and one loose one, and R1 reported: {found:#?}"
    );

    let anchored = about(&found, "renderOutput");
    assert_eq!(
        anchored.level, "warning",
        "a name pinned to a file is answered by that file: {}",
        anchored.message
    );
    assert!(
        anchored.message.contains("src/parser.ts"),
        "the finding should name the file the paragraph pinned it to: {}",
        anchored.message
    );

    let loose = about(&found, "runFixture");
    assert_eq!(
        loose.level, "note",
        "a heading ends the anchor, so the name below it stands on its own: {}",
        loose.message
    );
    assert!(
        !loose.message.contains("src/parser.ts"),
        "an unanchored name is answered by the tree and names no file: {}",
        loose.message
    );
}

#[test]
fn a_name_a_directory_anchors_is_judged_against_everything_under_it() {
    let found = findings("directory", "fire");
    assert_eq!(
        found.len(),
        1,
        "the two names under `src/` resolve there and the third does not: {found:#?}"
    );
    let finding = about(&found, "renderOutput");
    assert_eq!(finding.level, "warning");
    assert!(
        finding.message.contains("directory `src/`"),
        "the finding should name the directory the paragraph pinned it to: {}",
        finding.message
    );
}

#[test]
fn a_markdown_link_is_judged_by_its_destination_alone() {
    let found = findings("links", "fire");
    assert_eq!(
        found.len(),
        3,
        "an inline link, a reference definition and a link relative to its own document point nowhere, and R1 reported: {found:#?}"
    );
    for (document, destination) in [
        ("README.md", "`./docs/guide.md`"),
        ("README.md", "`docs/notes.md`"),
        ("docs/record.md", "`./gone.md`"),
    ] {
        let finding = about(&found, destination);
        assert_eq!(
            finding.path, document,
            "{destination} is written in {document}"
        );
        assert_eq!(finding.level, "warning");
    }
    assert!(
        found.iter().all(|finding| !finding.message.contains("](")),
        "a link's text and its destination are two things, never one path: {found:#?}"
    );
}

#[test]
fn a_path_written_from_a_source_root_resolves_by_its_tail_and_a_brace_pattern_by_its_expansions() {
    let found = findings("tails", "fire");
    assert_eq!(
        found.len(),
        4,
        "an anchored name the file lacks, an ambiguous tail, one missing expansion and a tail cut inside a name, and R1 reported: {found:#?}"
    );

    let anchored = about(&found, "killPane");
    assert_eq!(
        anchored.level, "warning",
        "`adapters/tmux.ts` is the tail of one tracked path, so it resolves and pins the name beside it: {}",
        anchored.message
    );
    assert!(
        anchored.message.contains("`src/adapters/tmux.ts`"),
        "the finding should name the file the tail resolved to: {}",
        anchored.message
    );

    let ambiguous = about(&found, "`util/index.ts`");
    assert_eq!(ambiguous.level, "warning");
    for meant in ["`src/util/index.ts`", "`test/util/index.ts`"] {
        assert!(
            ambiguous.message.contains(meant),
            "an ambiguous tail is reported by the paths it could mean, and {meant} is one: {}",
            ambiguous.message
        );
    }
    assert!(
        !ambiguous.message.contains("holds nothing there"),
        "a tail several paths end in is not a path the tree lacks: {}",
        ambiguous.message
    );

    let braces = about(&found, "fake-{claude,codex,gemini}.sh");
    assert_eq!(braces.level, "warning");
    assert!(
        braces.message.contains("`test/fixtures/fake-gemini.sh`"),
        "the expansion that is missing is named: {}",
        braces.message
    );
    for present in [
        "`test/fixtures/fake-claude.sh`",
        "`test/fixtures/fake-codex.sh`",
    ] {
        assert!(
            !braces.message.contains(present),
            "{present} is in the tree, so the finding leaves it out: {}",
            braces.message
        );
    }

    let cut = about(&found, "`apters/tmux.ts`");
    assert!(
        cut.message.contains("holds nothing there"),
        "a tail is matched on whole path components, so a cut inside a name resolves to nothing: {}",
        cut.message
    );
}

#[test]
fn a_name_docs_external_lists_is_never_reported_and_one_it_does_not_list_still_is() {
    let found = findings("external", "fire");
    assert_eq!(
        found.len(),
        2,
        "`[docs] external` covers a file name, a glob of paths, a variable and a glob of variables, and the two names it does not list are reported: {found:#?}"
    );
    let file = about(&found, "`bind.sh`");
    assert_eq!(file.level, "warning");
    let variable = about(&found, "`OPENCODE_CONFIG_DIR`");
    assert_eq!(variable.level, "note");
    for listed in [
        "`meta.json`",
        "`stop.sh`",
        "state/hooks/notify.sh",
        "GEMINI_MODEL",
        "TMUX_PANE",
    ] {
        assert!(
            found
                .iter()
                .all(|finding| !finding.message.contains(listed)),
            "{listed} is a name the repository said lives outside the tree: {found:#?}"
        );
    }
}

#[test]
fn a_path_set_aside_by_exclude_is_still_there_and_one_that_is_not_is_reported() {
    let found = findings("exclude", "fire");
    assert_eq!(
        found.len(),
        1,
        "the excluded directory is in the repository and the file cited inside it is not, and R1 reported: {found:#?}"
    );
    let finding = about(&found, "subtract.ts");
    assert!(
        finding.message.contains("holds nothing there"),
        "a file no excluded path holds is as missing as any other: {}",
        finding.message
    );
}

#[test]
fn nothing_is_reported_when_every_citation_still_resolves() {
    for lang in [
        "paths",
        "commands",
        "flags",
        "symbols",
        "lines",
        "anchors",
        "directory",
        "links",
        "tails",
        "external",
        "exclude",
        "relative",
    ] {
        let found = findings(lang, "silent");
        assert!(
            found.is_empty(),
            "R1/{lang}/silent cites nothing that is gone, and weeder reported: {found:#?}"
        );
    }
}

/// A name the code holds in a string is one the program still carries: an
/// allowlist of variables, a case label, the shell held in a template. Each
/// language's fixture cites four names its code holds only that way, and a
/// fifth its code only mentions in a comment, which is the one R1 exists to
/// find. The finding says what R1 checked and found missing, and nothing more.
#[test]
fn a_name_the_code_quotes_is_known_and_one_only_a_comment_mentions_is_not() {
    for lang in ["ts", "py", "rs", "go"] {
        let found = findings(lang, "quoted");
        assert_eq!(
            found.len(),
            1,
            "R1/{lang}/quoted cites four names its code quotes and one only a comment mentions, and weeder reported: {found:#?}"
        );
        let finding = &found[0];
        assert_eq!(
            finding.level, "note",
            "{lang}: nothing pins the name to a place"
        );
        assert!(
            finding.message.starts_with(
                "the docs cite the symbol `CHILD_SESSION`, and no code declares, uses or quotes `CHILD_SESSION`."
            ),
            "{lang}: the finding names the name a comment alone carries, and says what was looked for: {}",
            finding.message
        );
    }
}

/// A document that cites another codebase reads to R1 as a document full of
/// stale paths, and the settings that answer it are a person's to write. The
/// first finding in each document names them, once, so a flood of R1 findings
/// carries its own way out without every finding repeating it (#102, #86).
#[test]
fn the_first_r1_finding_in_a_document_names_the_settings_for_citations_of_elsewhere() {
    let repo = common::Repo::init();
    repo.write("src/app.ts", "export const app = 1;\n");
    repo.write(
        "docs/research.md",
        "# Another codebase\n\nIts entry is `src/main/boot.ts`.\n\nIts store is `src/store/db.ts`.\n",
    );
    repo.commit("a document about another codebase");
    let run = repo.weeder(&["scan", "--format", "sarif"]);
    let r1: Vec<Finding> = run
        .findings()
        .into_iter()
        .filter(|finding| finding.rule == "R1" && finding.path == "docs/research.md")
        .collect();
    assert_eq!(
        r1.len(),
        2,
        "both stale paths are reported\n{}",
        run.output()
    );
    let hinted: Vec<&Finding> = r1
        .iter()
        .filter(|finding| {
            finding.message.contains("[[overrides]]") && finding.message.contains("[docs] external")
        })
        .collect();
    assert_eq!(
        hinted.len(),
        1,
        "the settings are named once per document\n{}",
        run.output()
    );
    let first = r1.iter().filter_map(|finding| finding.line).min();
    assert_eq!(hinted[0].line, first, "on the document's first finding");
}

#[test]
fn a_path_that_starts_with_dots_is_read_from_the_document_that_writes_it() {
    // #224: `../target.md` in code marks was asked of the root alone, so one
    // that resolves was reported beside the link that says the same thing.
    let found = findings("relative", "fire");
    assert_eq!(
        found.len(),
        3,
        "a file gone from the folder above, one gone from both readings of `./`, and a line past the end of a file that is there: {found:#?}"
    );
    for (cited, said) in [
        ("`../gone.md`", "holds nothing there"),
        ("`./gone.sh`", "holds nothing there"),
        ("`../target.md:40`", "`docs/x/target.md` is"),
    ] {
        let finding = about(&found, cited);
        assert_eq!(finding.path, "docs/x/y/cites.md");
        assert_eq!(finding.level, "warning");
        assert!(finding.message.contains(said), "{}", finding.message);
    }
}
