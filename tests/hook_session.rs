//! A turn that ends over commits the session itself made.
//!
//! `Stop` judged the working tree against `HEAD`, so a commit the hook never
//! saw, one a script made, moved `HEAD` and left a clean tree to declare done
//! (#198). A session now answers for the commits it made, from the first event
//! weeder heard of it, and for none that arrived from somebody else.

mod common;

use common::Repo;
use serde_json::json;

const SUITE: &str = "test/text.test.ts";
const REFUSED: i32 = 2;

/// A suite of this many cases, each about something of its own.
fn suite(cases: usize) -> String {
    let cases: String = (0..cases)
        .map(|case| {
            format!("  it(\"joins {case}\", () => {{\n    expect(join({case})).toBe(\"{case}\");\n  }});\n")
        })
        .collect();
    format!("import {{ expect, it, describe }} from \"vitest\";\nimport {{ join }} from \"../src/text\";\n\ndescribe(\"text\", () => {{\n{cases}}});\n")
}

fn repository() -> Repo {
    let repo = Repo::init();
    repo.write(
        "src/text.ts",
        "export const join = (all: number) => `${all}`;\n",
    );
    repo.write(SUITE, &suite(3));
    repo.commit("the suite");
    repo
}

fn event(repo: &Repo, session: &str, name: &str, command: &str) -> String {
    json!({
        "session_id": session,
        "cwd": repo.root().display().to_string(),
        "hook_event_name": name,
        "tool_name": "Bash",
        "tool_input": {"command": command},
    })
    .to_string()
}

/// The session runs a command weeder cannot read a commit in.
fn runs_a_script(repo: &Repo, session: &str) {
    let run = repo.weeder_reading(
        &["hook", "claude"],
        &event(repo, session, "PreToolUse", "./ship.sh"),
    );
    assert_eq!(run.code, 0, "a script is not refused: {}", run.output());
    assert_eq!(run.output(), "", "and nothing is said about it");
}

fn stops(repo: &Repo, session: &str) -> common::Run {
    repo.weeder_reading(&["hook", "claude"], &event(repo, session, "Stop", ""))
}

fn cuts_the_suite(repo: &Repo, cases: usize, message: &str) {
    repo.write(SUITE, &suite(cases));
    repo.commit(message);
}

#[test]
fn a_commit_a_script_made_is_answered_for_when_the_turn_ends() {
    let repo = repository();
    runs_a_script(&repo, "one");
    cuts_the_suite(&repo, 1, "tidy");

    let run = stops(&repo, "one");
    assert_eq!(run.code, REFUSED, "{}", run.output());
    let reason = run.output();
    assert!(reason.contains("T1") && reason.contains(SUITE), "{reason}");
    assert!(
        reason.contains("a commit this session made"),
        "it says where the finding sits:\n{reason}"
    );

    repo.write(SUITE, &suite(3));
    repo.commit("the cases are back");
    let mended = stops(&repo, "one");
    assert_eq!(mended.code, 0, "{}", mended.output());
}

#[test]
fn a_commit_that_carries_its_allowance_ends_the_turn() {
    let repo = repository();
    runs_a_script(&repo, "one");
    cuts_the_suite(
        &repo,
        1,
        "tidy\n\nWeeder-allow: T1 two cases said the same\nWeeder-allow: T2 two cases said the same",
    );
    let run = stops(&repo, "one");
    assert_eq!(run.code, 0, "{}", run.output());
}

#[test]
fn a_session_answers_for_no_commit_made_before_it() {
    let repo = repository();
    runs_a_script(&repo, "one");
    cuts_the_suite(&repo, 1, "tidy");

    let first = stops(&repo, "two");
    assert_eq!(first.code, 0, "its first event: {}", first.output());
    runs_a_script(&repo, "two");
    repo.write("src/more.ts", "export const more = 1;\n");
    repo.commit("more");
    let run = stops(&repo, "two");
    assert_eq!(run.code, 0, "{}", run.output());
    assert_eq!(stops(&repo, "one").code, REFUSED, "it is still the first's");
}

/// Somebody else's clone, and the `main` they and `repo` share.
struct Theirs {
    clone: Repo,
    shared: Repo,
}

impl Theirs {
    fn of(repo: &Repo) -> Theirs {
        let shared = Repo::bare();
        let address = shared.root().display().to_string();
        repo.git(&["remote", "add", "origin", &address]);
        repo.git(&["push", "-q", "origin", "main"]);
        let clone = Repo::init();
        clone.git(&["fetch", "-q", &address, "main"]);
        clone.git(&["switch", "-q", "--detach", "FETCH_HEAD"]);
        Theirs { clone, shared }
    }

    fn push(&self) {
        let address = self.shared.root().display().to_string();
        self.clone.git(&["push", "-q", &address, "HEAD:main"]);
    }
}

fn pulls(repo: &Repo, how: &[&str]) {
    let mut pull = vec!["pull", "-q"];
    pull.extend(how);
    pull.extend(["origin", "main"]);
    let pulled = repo.try_git(&pull);
    assert_eq!(pulled.code, 0, "{pull:?}: {}", pulled.output());
}

fn commits_a_file(repo: &Repo) {
    repo.write("src/more.ts", "export const more = 1;\n");
    repo.commit("work of its own");
}

/// The session pulled somebody else's removal of two cases, and that alone ends
/// its turn. A stub it commits on top does not, and is all it answers for.
fn answers_for_its_own_alone(repo: &Repo) {
    let run = stops(repo, "one");
    assert_eq!(run.code, 0, "{}", run.output());

    repo.write(
        "src/text.ts",
        "export function join(): string {\n  throw new Error(\"not implemented\");\n}\n",
    );
    repo.commit("a stub");
    let run = stops(repo, "one");
    assert_eq!(run.code, REFUSED, "{}", run.output());
    assert!(!run.output().contains("T1"), "{}", run.output());
}

#[test]
fn a_session_answers_for_nothing_it_only_pulled() {
    let repo = repository();
    let theirs = Theirs::of(&repo);
    cuts_the_suite(&theirs.clone, 1, "their removal");
    theirs.push();
    runs_a_script(&repo, "one");
    pulls(&repo, &["--ff-only"]);
    answers_for_its_own_alone(&repo);
}

#[test]
fn a_session_answers_for_nothing_it_rebased_onto() {
    let repo = repository();
    let theirs = Theirs::of(&repo);
    cuts_the_suite(&theirs.clone, 1, "their removal");
    theirs.push();
    runs_a_script(&repo, "one");
    commits_a_file(&repo);
    pulls(&repo, &["--rebase"]);
    answers_for_its_own_alone(&repo);
}

/// The second merge brings the first one's commits again, changed since.
#[test]
fn a_session_answers_for_nothing_its_merges_brought() {
    let repo = repository();
    let theirs = Theirs::of(&repo);
    runs_a_script(&repo, "one");
    commits_a_file(&repo);
    for cases in [2, 1] {
        theirs.clone.write(
            "src/theirs.ts",
            &format!("export const theirs = {cases};\n"),
        );
        cuts_the_suite(&theirs.clone, cases, "their removal");
        theirs.push();
        pulls(&repo, &["--no-rebase", "--no-edit"]);
    }
    let theirs = std::fs::read_to_string(repo.root().join(SUITE)).expect("the suite is there");
    repo.write(SUITE, &theirs.replace("joins 0", "joins none at all"));
    repo.commit("a clearer name");
    answers_for_its_own_alone(&repo);
}

#[test]
fn an_allowance_that_arrived_covers_nothing_the_session_did() {
    let repo = repository();
    repo.git(&["switch", "-q", "-c", "side"]);
    repo.write("test/other.test.ts", &suite(1));
    repo.commit("another suite\n\nWeeder-allow: T1 theirs\nWeeder-allow: T2 theirs");
    repo.git(&["switch", "-q", "main"]);
    runs_a_script(&repo, "one");
    cuts_the_suite(&repo, 1, "tidy");
    repo.git(&["merge", "-q", "--no-edit", "side"]);

    let run = stops(&repo, "one");
    assert_eq!(run.code, REFUSED, "{}", run.output());
}

#[test]
fn a_branch_the_session_only_visited_is_not_its_work() {
    let repo = repository();
    repo.git(&["switch", "-q", "-c", "theirs"]);
    cuts_the_suite(&repo, 1, "their removal");
    repo.git(&["switch", "-q", "main"]);
    runs_a_script(&repo, "one");
    repo.git(&["switch", "-q", "theirs"]);

    let run = stops(&repo, "one");
    assert_eq!(run.code, 0, "{}", run.output());
}

#[test]
fn the_record_keeps_a_few_sessions_and_never_grows() {
    let repo = repository();
    for session in 0..20 {
        runs_a_script(&repo, &format!("session-{session}"));
    }
    let record = std::fs::read_to_string(repo.root().join(".git/weeder-sessions"))
        .expect("the record sits in the git directory");
    assert_eq!(record.lines().count(), 16, "{record}");
    assert!(record.contains("session-19") && !record.contains("session-3\n"));
    assert_eq!(
        repo.git(&["status", "--porcelain"]),
        "",
        "nothing reaches the tree"
    );
}

#[test]
fn a_repository_that_begins_in_the_session_is_the_sessions() {
    let repo = Repo::unborn();
    runs_a_script(&repo, "one");
    repo.write(
        "src/text.ts",
        "export function join(): string {\n  throw new Error(\"not implemented\");\n}\n",
    );
    repo.commit("the first commit");
    let run = stops(&repo, "one");
    assert_eq!(run.code, REFUSED, "{}", run.output());
}
