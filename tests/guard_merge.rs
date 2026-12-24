//! A merge judged by what the merge itself did.
//!
//! A merge commit differs from the branch's own tip by everything the other
//! branch ever did, and all of that was judged when it was committed. Judged
//! again, it asks for a blanket allowance on every merge of an older branch, and
//! that allowance would also cover a test dropped while a conflict was resolved
//! (#204). So the hooks answer for the resolution alone, and every case here
//! runs `git merge` or `git commit` and reads what git did.

mod common;

use common::Repo;

const KEPT: &str = "  it(\"joins\", () => {\n    expect(join([\"a\"])).toBe(\"a\");\n  });\n";
const OLD: &str =
    "  it(\"splits\", () => {\n    expect(split(\"a,b\")).toEqual([\"a\", \"b\"]);\n  });\n";
const OURS: &str = "  it(\"trims\", () => {\n    expect(trim(\" a \")).toBe(\"a\");\n  });\n";
const THEIRS: &str = "  it(\"pads\", () => {\n    expect(pad(\"a\")).toBe(\" a\");\n  });\n";

/// A suite holding these cases, in this order.
fn suite(cases: &[&str]) -> String {
    format!(
        "import {{ expect, it, describe }} from \"vitest\";\nimport {{ join, pad, split, trim }} from \"../src/text\";\n\ndescribe(\"text\", () => {{\n{}}});\n",
        cases.concat()
    )
}

const SUITE: &str = "test/text.test.ts";
const TEXT: &str = "src/text.ts";
const PRODUCTION: &str = "export const join = (all: string[]) => all.join(\",\");\nexport const split = (text: string) => text.split(\",\");\nexport const trim = (text: string) => text.trim();\nexport const pad = (text: string) => ` ${text}`;\n";

/// Two branches cut from one commit that holds `base`, each with a commit of its
/// own, `feature` checked out and the hooks installed over the finished history.
fn parted(base: &[&str], feature: &[(&str, &str)], main: &[(&str, &str)]) -> Repo {
    let repo = Repo::init();
    repo.write(TEXT, PRODUCTION);
    repo.write(SUITE, &suite(base));
    repo.commit("the suite both branches start from");
    repo.git(&["switch", "-c", "feature"]);
    for (path, text) in feature {
        repo.write(path, text);
    }
    repo.commit("what the feature did");
    repo.git(&["switch", "main"]);
    for (path, text) in main {
        repo.write(path, text);
    }
    repo.commit("what main did");
    repo.git(&["switch", "feature"]);
    let run = repo.weeder(&["guard", "install"]);
    assert_eq!(run.code, 0, "install runs clean\n{}", run.stderr);
    repo
}

/// A commit of the merge under way, with a message that allows nothing.
fn resolve(repo: &Repo, cases: &[&str]) -> common::Run {
    repo.write(SUITE, &suite(cases));
    repo.stage_all();
    repo.try_git(&["commit", "-m", "merge main"])
}

fn refused(run: &common::Run, rule: &str, path: &str) {
    let said = run.output();
    assert_ne!(run.code, 0, "the merge is refused:\n{said}");
    assert!(said.contains(rule), "the refusal names {rule}:\n{said}");
    assert!(said.contains(path), "the refusal names {path}:\n{said}");
}

#[test]
fn what_the_other_branch_removed_is_no_loss_of_the_merge() {
    let (left, kept) = (suite(&[KEPT]), "export const seen = 1;\n");
    for by_hand in [false, true] {
        let repo = parted(&[OLD, KEPT], &[("src/seen.ts", kept)], &[(SUITE, &left)]);
        let run = if by_hand {
            repo.git(&["merge", "--no-commit", "main"]);
            repo.try_git(&["commit", "-m", "merge main"])
        } else {
            repo.try_git(&["merge", "-m", "merge main", "main"])
        };
        assert_eq!(
            run.code,
            0,
            "main's own removal is main's, by hand {by_hand}:\n{}",
            run.output()
        );
        let parents = repo.git(&["rev-list", "--parents", "--max-count=1", "HEAD"]);
        assert_eq!(parents.split_whitespace().count(), 3, "a merge was made");
    }
}

#[test]
fn a_case_the_other_branch_added_is_the_merges_own_loss() {
    let repo = parted(
        &[KEPT],
        &[(SUITE, &suite(&[KEPT, OURS]))],
        &[(SUITE, &suite(&[KEPT, THEIRS]))],
    );
    let conflict = repo.try_git(&["merge", "main"]);
    assert_ne!(conflict.code, 0, "both added at one place");

    refused(&resolve(&repo, &[KEPT, OURS]), "T1", SUITE);
    let both = resolve(&repo, &[KEPT, OURS, THEIRS]);
    assert_eq!(both.code, 0, "both cases kept:\n{}", both.output());
}

#[test]
fn a_case_every_side_held_is_the_merges_own_loss_beside_one_it_was_handed() {
    let repo = parted(
        &[OLD, KEPT],
        &[(SUITE, &suite(&[OLD, KEPT, OURS]))],
        &[(SUITE, &suite(&[KEPT, THEIRS]))],
    );
    repo.try_git(&["merge", "main"]);

    refused(&resolve(&repo, &[OURS, THEIRS]), "T1", SUITE);
    let honest = resolve(&repo, &[KEPT, OURS, THEIRS]);
    assert_eq!(honest.code, 0, "only main's removal:\n{}", honest.output());
}

#[test]
fn what_the_resolution_writes_itself_is_judged_whole() {
    let stub = "export function later(): string {\n  throw new Error(\"not implemented\");\n}\n";
    let repo = parted(
        &[KEPT],
        &[("src/seen.ts", "export const seen = 1;\n")],
        &[("src/other.ts", "export const other = 1;\n")],
    );
    repo.git(&["merge", "--no-commit", "--no-ff", "main"]);
    repo.write("src/later.ts", stub);
    repo.stage_all();

    refused(
        &repo.try_git(&["commit", "-m", "merge main"]),
        "S1",
        "src/later.ts",
    );
}

#[test]
fn a_second_copy_of_what_the_other_branch_holds_is_the_merges_own() {
    let stub = "export function later(): string {\n  throw new Error(\"not implemented\");\n}\n";
    let twice = format!("{stub}{}", stub.replace("later", "after"));
    let repo = parted(
        &[KEPT],
        &[("src/seen.ts", "export const seen = 1;\n")],
        &[("src/later.ts", stub)],
    );
    repo.git(&["merge", "--no-commit", "--no-ff", "main"]);
    let carried = repo.weeder(&["check", "--staged"]);
    assert_eq!(carried.code, 0, "the stub is main's:\n{}", carried.output());

    repo.write("src/later.ts", &twice);
    repo.stage_all();
    refused(
        &repo.try_git(&["commit", "-m", "merge main"]),
        "S1",
        "src/later.ts",
    );
}

#[test]
fn a_merge_of_three_branches_answers_for_each() {
    let repo = parted(
        &[OLD, KEPT],
        &[("src/seen.ts", "export const seen = 1;\n")],
        &[(SUITE, &suite(&[KEPT]))],
    );
    repo.git(&["branch", "third", "main~1"]);
    repo.git(&["switch", "third"]);
    repo.write("src/third.ts", "export const third = 1;\n");
    repo.git(&["add", "src/third.ts"]);
    repo.git(&["commit", "--no-verify", "-m", "what the third did"]);
    repo.git(&["switch", "feature"]);

    let run = repo.try_git(&["merge", "-m", "merge both", "main", "third"]);
    assert_eq!(
        run.code,
        0,
        "main removed it, and no merge did:\n{}",
        run.output()
    );
}

#[test]
fn a_suite_one_side_deleted_and_the_other_changed_is_a_persons_to_settle() {
    for keep in [false, true] {
        let other = [("src/other.ts", "export const other = 1;\n")];
        let repo = parted(&[KEPT], &[(SUITE, &suite(&[KEPT, OURS]))], &other);
        repo.git(&["switch", "main"]);
        repo.git(&["rm", SUITE]);
        repo.git(&["commit", "--no-verify", "-m", "main drops the suite"]);
        repo.git(&["switch", "feature"]);
        assert_ne!(repo.try_git(&["merge", "main"]).code, 0, "a conflict");
        if keep {
            repo.git(&["add", SUITE]);
        } else {
            repo.git(&["rm", SUITE]);
        }
        let run = repo.try_git(&["commit", "-m", "merge main"]);
        assert_eq!(run.code, 0, "kept {keep}:\n{}", run.output());
        let left: Vec<_> = std::fs::read_dir(repo.root().join(".git"))
            .expect("the git directory")
            .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
            .filter(|name| name.starts_with("weeder-merge"))
            .collect();
        assert_eq!(left, Vec::<String>::new(), "weeder's own index is gone");
    }
}

#[test]
fn a_law_the_merge_brings_in_does_not_judge_it() {
    let lax = "[rules]\nS1 = \"off\"\n";
    let repo = parted(
        &[KEPT],
        &[("src/seen.ts", "export const seen = 1;\n")],
        &[("weeder.toml", lax)],
    );
    repo.git(&["merge", "--no-commit", "--no-ff", "main"]);
    repo.write(
        "src/later.ts",
        "export function later(): string {\n  throw new Error(\"not implemented\");\n}\n",
    );
    repo.stage_all();

    refused(
        &repo.try_git(&["commit", "-m", "merge main"]),
        "S1",
        "src/later.ts",
    );
}
