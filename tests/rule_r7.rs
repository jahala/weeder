//! R7, a module nothing that runs reaches (#12).
//!
//! Each `fire` is a small program with two modules it no longer reaches: one
//! nothing imports, and one only its own tests do, which is the one R2 cannot
//! see. Each `silent` holds every other way into a file the language has: a
//! manifest or a page that names it, a path another program loads it by, an
//! import made while running, a script run by hand, and a folder of samples
//! nobody was ever meant to import.

mod common;

use common::{fixture, Finding, Repo};

/// The module nothing reaches, and the one only its tests do.
const LANGUAGES: [(&str, &str, &str); 4] = [
    ("ts", "src/legacy.ts", "src/report.ts"),
    ("py", "src/app/legacy.py", "src/app/report.py"),
    ("rs", "src/legacy.rs", "src/report.rs"),
    ("go", "legacy/legacy.go", "report/report.go"),
];

#[test]
fn a_module_no_program_reaches_is_named_and_so_is_one_only_its_tests_do() {
    for (lang, orphan, tested) in LANGUAGES {
        let found = reported(&fixture("R7", lang, "fire"));
        let paths: Vec<&str> = found.iter().map(|finding| finding.path.as_str()).collect();
        assert_eq!(paths, [orphan, tested], "{lang}: {found:#?}");
        assert!(
            found.iter().all(|finding| finding.level == "warning"),
            "{lang}: a scan never blocks"
        );
        assert!(
            found[0]
                .message
                .starts_with("nothing that runs reaches this module."),
            "{lang}: {}",
            found[0].message
        );
        assert!(
            found[1]
                .message
                .starts_with("only its own tests reach this module."),
            "{lang}: {}",
            found[1].message
        );
    }
}

#[test]
fn a_file_with_another_way_in_is_left_alone() {
    for (lang, _, _) in LANGUAGES {
        assert_eq!(
            reported(&fixture("R7", lang, "silent")),
            Vec::new(),
            "{lang}"
        );
    }
}

/// A module joins the program again by one import, and leaves it by one.
#[test]
fn one_import_is_the_whole_difference() {
    let repo = fixture("R7", "ts", "fire");
    repo.write(
        "src/text.ts",
        "export { rows } from \"./legacy\";\n\nexport function trim(text: string): string {\n  return text.trim();\n}\n",
    );
    let found = reported(&repo);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].path, "src/report.ts");
}

fn reported(repo: &Repo) -> Vec<Finding> {
    let run = repo.weeder(&["scan", "--rules", "R7"]);
    assert_eq!(run.code, 0, "{}", run.output());
    run.findings()
}
