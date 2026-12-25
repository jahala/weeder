//! What `cargo publish` would send. crates.io refuses a crate that names no
//! description or licence, and cargo sends every tracked file it is not told to
//! leave behind, so both are read here, from cargo's own answers, rather than
//! on the day a release is dispatched.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// What the crate is made of: the source, and the papers that go with it.
/// cargo adds its own three, the manifest as written, the lock file and the
/// commit it was packaged from.
const CARRIED: [&str; 7] = [
    ".cargo_vcs_info.json",
    "Cargo.lock",
    "Cargo.toml",
    "Cargo.toml.orig",
    "LICENSE",
    "README.md",
    "src/",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

fn cargo(arguments: &[&str]) -> String {
    let run = Command::new(env!("CARGO"))
        .args(arguments)
        .current_dir(root())
        .output()
        .expect("cargo runs");
    assert!(
        run.status.success(),
        "cargo {arguments:?}: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    String::from_utf8(run.stdout).expect("cargo answers in utf-8")
}

#[test]
fn the_crate_says_what_crates_io_asks_every_crate_to_say() {
    let answer: Value =
        serde_json::from_str(&cargo(&["metadata", "--format-version", "1", "--no-deps"]))
            .expect("cargo metadata is json");
    let weeder = answer["packages"]
        .as_array()
        .expect("the workspace holds packages")
        .iter()
        .find(|package| package["name"] == "weeder")
        .expect("and weeder is one of them");
    let npm: Value = serde_json::from_str(
        &std::fs::read_to_string(root().join("npm/package.json")).expect("the wrapper's manifest"),
    )
    .expect("is json");

    for field in ["description", "license"] {
        assert_eq!(
            weeder[field], npm[field],
            "Cargo.toml and npm/package.json say one thing about weeder's {field}"
        );
        assert!(
            weeder[field].as_str().is_some_and(|said| !said.is_empty()),
            "crates.io refuses a crate with no {field}"
        );
    }
}

#[test]
fn the_crate_carries_the_source_and_leaves_the_specimens_at_home() {
    let listed = cargo(&["package", "--list", "--allow-dirty", "--package", "weeder"]);
    // cargo writes the separator of the platform it runs on.
    let listed: Vec<String> = listed.lines().map(|line| line.replace('\\', "/")).collect();

    assert!(
        listed.iter().any(|path| path == "src/main.rs"),
        "the binary's source is in the crate: {listed:#?}"
    );
    let strays: Vec<&String> = listed
        .iter()
        .filter(|path| {
            !CARRIED.iter().any(|carried| {
                path.as_str() == *carried || (carried.ends_with('/') && path.starts_with(carried))
            })
        })
        .collect();
    assert!(
        strays.is_empty(),
        "{} files no build of weeder reads would be published, {:?} among them",
        strays.len(),
        strays.first()
    );
}
