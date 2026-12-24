//! What every workflow has to say the same way: which Rust, and which action.
//!
//! On 2026-11-13 the toolchain was whatever `stable` meant that day, a new
//! clippy arrived overnight, and every branch went red with no change of ours
//! behind it (#165). `rust-toolchain.toml` is the one home of the version now,
//! and a workflow that names a Rust of its own would be a second.
//!
//! An action is pinned by its commit, and the comment beside the commit says
//! which release that is. The bot that proposes bumps rewrites a comment that
//! is a plain version and leaves any other wording as it was, which is how a
//! v7 commit came to be labelled v6 (#154).

use std::path::Path;

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// Every workflow, and the action itself, by name with its text.
fn workflows() -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut found: Vec<(String, String)> = std::fs::read_dir(root.join(".github/workflows"))
        .expect("the workflows can be listed")
        .map(|entry| entry.expect("a workflow can be read").path())
        .chain([root.join("action.yml")])
        .map(|path| {
            let name = path.file_name().expect("a file has a name");
            (name.to_string_lossy().into_owned(), read(&path))
        })
        .collect();
    found.sort();
    assert!(found.len() > 4, "the workflows are where they were");
    found
}

/// Whether `text` is a version of three numbers.
fn is_exact(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
}

#[test]
fn the_rust_version_is_written_once_and_every_workflow_installs_that_one() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let pin: toml::Value =
        toml::from_str(&read(&root.join("rust-toolchain.toml"))).expect("the pin is toml");
    let channel = pin["toolchain"]["channel"]
        .as_str()
        .expect("the pin names a channel");
    assert!(
        is_exact(channel),
        "`{channel}` moves on its own, and the pin exists so that nothing does"
    );

    const INSTALL: &str = "rustup toolchain install";
    for (name, text) in workflows() {
        let mut jobs_with_cargo = 0;
        for (at, line) in text.lines().enumerate() {
            let line = line.trim_start().trim_start_matches("- ");
            assert!(
                !line.starts_with("uses:") || !line.contains("toolchain"),
                "{name}:{} installs a Rust of its own: {line}",
                at + 1
            );
            if let Some(rest) = line
                .strip_prefix("run: ")
                .filter(|run| run.contains(INSTALL))
            {
                jobs_with_cargo += 1;
                let named = rest
                    .split('#')
                    .next()
                    .unwrap_or_default()
                    .split_whitespace()
                    .skip(3)
                    .find(|word| !word.starts_with("--"));
                assert_eq!(named, None, "{name}:{} names a Rust of its own", at + 1);
            }
        }
        if text.contains("cargo ") && name != "action.yml" {
            assert!(
                jobs_with_cargo > 0,
                "{name} runs cargo and never installs the pinned toolchain"
            );
        }
    }
}

#[test]
fn every_action_is_pinned_by_commit_beside_the_exact_release_it_is() {
    let mut pinned = 0;
    for (name, text) in workflows() {
        for (at, line) in text.lines().enumerate() {
            let Some(used) = line
                .trim_start()
                .trim_start_matches("- ")
                .strip_prefix("uses: ")
            else {
                continue;
            };
            // The action this repository is, run by the tree of its own pull request.
            if used.trim() == "./" {
                continue;
            }
            let place = format!("{name}:{}", at + 1);
            let (action, label) = used
                .split_once(" # ")
                .unwrap_or_else(|| panic!("{place} does not say which release it pins: {used}"));
            let (_, commit) = action
                .split_once('@')
                .unwrap_or_else(|| panic!("{place} pins nothing: {used}"));
            assert!(
                commit.len() == 40 && commit.bytes().all(|byte| byte.is_ascii_hexdigit()),
                "{place} is not pinned by a full commit: {used}"
            );
            assert!(
                label.strip_prefix('v').is_some_and(is_exact),
                "{place} labels its commit `{label}`, which no bump will keep true; write the release, `v1.2.3`"
            );
            pinned += 1;
        }
    }
    assert!(
        pinned > 10,
        "the workflows use actions, and {pinned} were read"
    );
}

#[test]
fn a_review_waits_for_the_run_it_finds_and_never_cancels_it() {
    // Code scanning answers the findings weeder uploads with a review of its
    // own, which starts this workflow again while the first run is still going.
    // A run cancelled there is a red check nobody caused. Leaving the second run
    // out would be worse: GitHub counts a skipped check as one that passed.
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/ci/github.yml");
    let mut held = 0;
    for (name, text) in workflows()
        .into_iter()
        .chain([("examples/ci/github.yml".to_string(), read(&example))])
        .filter(|(_, text)| text.contains("\n  pull_request_review:"))
    {
        let cancels = text
            .lines()
            .find_map(|line| line.trim().strip_prefix("cancel-in-progress: "));
        assert_eq!(
            cancels,
            Some("${{ github.event_name == 'pull_request' }}"),
            "{name} lets a review cancel the run it finds"
        );
        held += 1;
    }
    assert_eq!(held, 2, "weeder's own workflow and the one it hands out");
}

/// Each job of a workflow, by its name with the lines it holds.
fn jobs(text: &str) -> Vec<(String, Vec<&str>)> {
    let mut found: Vec<(String, Vec<&str>)> = Vec::new();
    for line in text
        .lines()
        .skip_while(|line| *line != "jobs:")
        .skip(1)
        .filter(|line| !line.trim_start().starts_with('#'))
    {
        let named = line
            .strip_prefix("  ")
            .filter(|rest| !rest.starts_with(' '))
            .and_then(|rest| rest.strip_suffix(':'));
        match (named, found.last_mut()) {
            (Some(name), _) => found.push((name.to_string(), Vec::new())),
            (None, Some((_, held))) => held.push(line),
            (None, None) => {}
        }
    }
    found
}

/// GitHub runs these for nothing, and its terms ask for no more than the
/// project needs: no run on a timer over code nobody changed, no run left going
/// for a commit a newer push replaced, and no hung job left to burn the six
/// hours GitHub would otherwise give it. The workflow weeder hands out is held
/// to the same, because every repository that copies it runs it too.
#[test]
fn no_workflow_spends_a_runner_on_work_nobody_needs() {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/ci/github.yml");
    let mut held = 0;
    for (name, text) in workflows()
        .into_iter()
        .filter(|(name, _)| name != "action.yml")
        .chain([("examples/ci/github.yml".to_string(), read(&example))])
    {
        assert!(
            !text.contains("\n  schedule:"),
            "{name} runs on a timer, whether anything changed or not"
        );
        if text.contains("\n  pull_request:") {
            assert!(
                text.contains("\nconcurrency:\n") && text.contains("\n  cancel-in-progress: "),
                "{name} finishes its run for a commit a newer push replaced"
            );
        }
        for (job, lines) in jobs(&text) {
            let minutes = lines
                .iter()
                .find_map(|line| line.strip_prefix("    timeout-minutes: "))
                .and_then(|minutes| minutes.trim().parse::<u32>().ok());
            assert!(
                minutes.is_some_and(|minutes| minutes <= 60),
                "{name}: the job `{job}` has no limit of an hour or less: {minutes:?}"
            );
            held += 1;
        }
    }
    assert!(held >= 11, "every job is read, and {held} were");
}
