//! A cached checkout is whole or absent (#162).
//!
//! The brand check and the tilth-core check each keep a clone under the
//! temporary directory. On 2026-11-13 one of them was a skeleton: the system's
//! cleaner had taken the files nobody had read for a few days and left the
//! folders, so every later run failed on a folder git would not clone into.
//! `scripts/checkout-at.sh` is the one way either is kept, and it trusts a
//! folder only where git answers for every file in it.

mod common;

use std::path::{Path, PathBuf};

use common::Repo;
use tempfile::TempDir;

/// A repository to fetch from, with two files and a folder in its one commit.
fn source() -> (Repo, String) {
    let repo = Repo::init();
    repo.write("identity.md", "the brand\n");
    repo.write("contracts/schema.json", "{}\n");
    repo.commit("the source");
    let commit = repo.head();
    (repo, commit)
}

/// A git that ends every line it checks out with a carriage return, which is how
/// Git for Windows is installed.
fn converting(directory: &Path) -> PathBuf {
    let settings = directory.join("gitconfig");
    std::fs::write(&settings, "[core]\n\tautocrlf = true\n").expect("the settings are written");
    settings
}

/// The script's answer for `folder`, with what it sets aside kept in `aside`. The
/// machine it runs on converts line endings, and what it keeps must not be.
fn checkout(source: &Path, commit: &str, folder: &Path, aside: &Path) -> (i32, String) {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/checkout-at.sh");
    let output = common::bash(&script)
        .arg(source)
        .arg(commit)
        .arg(folder)
        .env("WEEDER_TRASH_INTO", aside)
        .env("GIT_CONFIG_GLOBAL", converting(aside))
        .output()
        .expect("bash should run the script");
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// A cache folder and the place beside it where a damaged checkout goes.
fn cache() -> (TempDir, PathBuf, PathBuf) {
    let directory = TempDir::new().expect("a cache directory");
    let aside = directory.path().join("aside");
    std::fs::create_dir_all(&aside).expect("a folder for what is set aside");
    let folder = directory.path().join("cache").join("source-at-commit");
    (directory, folder, aside)
}

fn holds_the_commit(folder: &Path) {
    for (path, text) in [
        ("identity.md", "the brand\n"),
        ("contracts/schema.json", "{}\n"),
    ] {
        let read = std::fs::read_to_string(folder.join(path))
            .unwrap_or_else(|error| panic!("{path} should be in the checkout: {error}"));
        assert_eq!(read, text, "{path} holds what the commit holds");
    }
}

#[test]
fn a_checkout_is_fetched_once_and_a_whole_one_is_left_as_it_is() {
    let (source, commit) = source();
    let (_directory, folder, aside) = cache();

    let (code, said) = checkout(source.root(), &commit, &folder, &aside);
    assert_eq!(code, 0, "the first run fetches: {said}");
    holds_the_commit(&folder);

    // A build writes into the checkout, and that is not damage.
    std::fs::write(folder.join("built.txt"), "a build's output\n").expect("a build writes");
    let (code, said) = checkout(source.root(), &commit, &folder, &aside);
    assert_eq!(code, 0, "the second run finds it whole: {said}");
    assert!(
        folder.join("built.txt").exists(),
        "a whole checkout is not fetched again: {said}"
    );

    let beside = std::fs::read_dir(folder.parent().expect("the cache"))
        .expect("the cache can be listed")
        .count();
    assert_eq!(beside, 1, "no half-made clone is left beside the checkout");
}

#[test]
fn a_checkout_the_cleaner_took_files_from_is_set_aside_and_fetched_again() {
    let (source, commit) = source();
    for damage in ["identity.md", ".git/HEAD", ".git/objects"] {
        let (_directory, folder, aside) = cache();
        let (code, said) = checkout(source.root(), &commit, &folder, &aside);
        assert_eq!(code, 0, "the first run fetches: {said}");

        std::fs::rename(folder.join(damage), aside.join("taken")).expect("the cleaner's work");
        let (code, said) = checkout(source.root(), &commit, &folder, &aside);
        assert_eq!(code, 0, "a checkout without {damage} is repaired: {said}");
        holds_the_commit(&folder);
        assert!(
            aside.join("source-at-commit").exists(),
            "the damaged one is set aside and not deleted: {said}"
        );
    }
}

#[test]
fn a_folder_with_no_repository_of_its_own_is_never_read_as_the_one_around_it() {
    let (source, commit) = source();
    let (_directory, _, aside) = cache();
    // The folder sits inside a repository at the very commit asked for, which
    // is what git answers for from inside it.
    let folder = source.root().join("cache");
    std::fs::create_dir_all(folder.join("contracts")).expect("a skeleton of folders");

    let (code, said) = checkout(source.root(), &commit, &folder, &aside);
    assert_eq!(code, 0, "the skeleton is replaced: {said}");
    holds_the_commit(&folder);
}

#[test]
fn a_commit_the_source_does_not_hold_leaves_nothing_behind() {
    let (source, _) = source();
    let (_directory, folder, aside) = cache();
    let absent = "0123456789012345678901234567890123456789";
    let (code, said) = checkout(source.root(), absent, &folder, &aside);
    assert_ne!(code, 0, "there is nothing to check out: {said}");
    assert!(!folder.exists(), "no folder claims to hold it: {said}");
    let beside = std::fs::read_dir(folder.parent().expect("the cache"))
        .expect("the cache can be listed")
        .count();
    assert_eq!(beside, 0, "the half-made clone is gone: {said}");
}
