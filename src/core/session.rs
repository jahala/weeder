//! Which commits a session made, out of git's own log of where `HEAD` has been.
//!
//! A turn that ends over a clean tree can still end over a commit no hook saw
//! (#198). git writes down every move of `HEAD` and what moved it, so all weeder
//! keeps is where a session began: from there, a move that made a commit is the
//! session's, and one that only arrived somewhere is not.

use std::collections::{BTreeMap, BTreeSet};

/// How many sessions a worktree's record holds. The oldest leaves when another
/// arrives, so the file never grows, and a session pushed out of it is judged on
/// its tree alone.
const KEPT: usize = 16;

/// One move of `HEAD`: where it went, when, and what git says moved it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Move {
    pub commit: String,
    pub at: String,
    pub how: String,
}

/// Where a session began: the newest move of `HEAD` at its first event, and
/// none where `HEAD` had not moved yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark(Option<(String, String)>);

/// How a record spells a session that began before the first commit.
const UNBORN: &str = "none";

/// Where the record says this session began.
#[must_use]
pub fn mark(record: &str, session: &str) -> Option<Mark> {
    let session = spelled(session);
    record.lines().find_map(|line| {
        let mut fields = line.split(' ');
        let (commit, at) = (fields.next()?, fields.next()?);
        (fields.next() == Some(session.as_str()))
            .then(|| Mark((commit != UNBORN).then(|| (commit.to_string(), at.to_string()))))
    })
}

/// The record with this session beginning at the newest of these moves.
#[must_use]
pub fn begun(record: &str, session: &str, moves: &[Move]) -> String {
    let (commit, at) = moves
        .first()
        .map_or((UNBORN, UNBORN), |newest| (&newest.commit, &newest.at));
    let mut lines: Vec<String> = record.lines().map(ToString::to_string).collect();
    lines.push(format!("{commit} {at} {}", spelled(session)));
    let kept = lines.split_off(lines.len().saturating_sub(KEPT));
    kept.join("\n") + "\n"
}

/// A session's name as one word, since a record is words on a line.
fn spelled(session: &str) -> String {
    session.split_whitespace().collect::<Vec<&str>>().join("-")
}

/// The commits made since a mark, out of the moves, newest first. A mark git no
/// longer remembers says nothing about what came after it.
#[must_use]
pub fn made(moves: &[Move], since: &Mark) -> BTreeSet<String> {
    let later = match &since.0 {
        None => moves.len(),
        Some((commit, at)) => moves
            .iter()
            .position(|one| one.commit == *commit && one.at == *at)
            .unwrap_or(0),
    };
    moves[..later]
        .iter()
        .filter(|one| makes_a_commit(&one.how))
        .map(|one| one.commit.clone())
        .collect()
}

/// Whether what git says moved `HEAD` wrote a commit there, rather than moved
/// it to one that already was. git names the command first, with the step of a
/// longer one in brackets, and then says what it did.
fn makes_a_commit(how: &str) -> bool {
    let (command, did) = how.split_once(": ").unwrap_or((how, ""));
    if did.to_ascii_lowercase().starts_with("fast-forward") {
        return false;
    }
    let step = ["pick", "squash", "fixup", "reword", "edit", "continue"]
        .iter()
        .any(|step| command.ends_with(&format!("({step})")));
    let first = command.split(' ').next().unwrap_or_default();
    step || matches!(first, "commit" | "cherry-pick" | "revert" | "am")
        || did.starts_with("Merge made by")
}

/// What a session's commits stand on: the commit they grew from, and the
/// commits they took in from elsewhere on the way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ground {
    /// `None` where the session made the first commit there is.
    pub from: Option<String>,
    pub brought: Vec<String>,
}

/// The ground under `head`, by the parents each made commit has, and `None`
/// where the session made nothing `head` holds.
#[must_use]
pub fn ground(
    head: &str,
    made: &BTreeSet<String>,
    parents: &BTreeMap<String, Vec<String>>,
) -> Option<Ground> {
    if !made.contains(head) {
        return None;
    }
    let mut from = None;
    let mut brought: Vec<String> = Vec::new();
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    // First parents first: the branch itself runs down them, and what joins
    // from the side was brought in.
    let mut line = vec![(head, true)];
    while let Some((commit, on_the_branch)) = line.pop() {
        if !seen.insert(commit) {
            continue;
        }
        if !made.contains(commit) {
            if on_the_branch {
                from = Some(commit.to_string());
            } else {
                brought.push(commit.to_string());
            }
            continue;
        }
        let parents = parents.get(commit).map(Vec::as_slice).unwrap_or_default();
        for (at, parent) in parents.iter().enumerate().rev() {
            line.push((parent, on_the_branch && at == 0));
        }
    }
    if from.is_none() && !brought.is_empty() {
        from = Some(brought.remove(0));
    }
    Some(Ground { from, brought })
}

#[cfg(test)]
mod tests {
    use super::{begun, ground, made, makes_a_commit, mark, Move};
    use std::collections::{BTreeMap, BTreeSet};

    fn moved(commit: &str, at: &str, how: &str) -> Move {
        Move {
            commit: commit.to_string(),
            at: at.to_string(),
            how: how.to_string(),
        }
    }

    #[test]
    fn git_says_which_moves_made_a_commit() {
        for how in [
            "commit: tidy",
            "commit (amend): tidy",
            "commit (merge): Merge main",
            "commit (initial): begin",
            "cherry-pick: tidy",
            "revert: Revert \"tidy\"",
            "am: tidy",
            "rebase (pick): tidy",
            "pull --rebase origin main (pick): tidy",
            "merge main: Merge made by the 'ort' strategy.",
        ] {
            assert!(makes_a_commit(how), "{how}");
        }
        for how in [
            "checkout: moving from main to commit",
            "merge main: Fast-forward",
            "pull -q: fast-forward",
            "cherry-pick: fast-forward",
            "reset: moving to HEAD~1",
            "rebase (start): checkout origin/main",
            "rebase (finish): returning to refs/heads/main",
            "clone: from somewhere",
            "",
        ] {
            assert!(!makes_a_commit(how), "{how}");
        }
    }

    #[test]
    fn a_session_made_only_what_came_after_its_mark() {
        let before = [
            moved("b", "2", "commit: two"),
            moved("a", "1", "commit: one"),
        ];
        let record = begun("", "one session", &before);
        let mark = mark(&record, "one session").expect("it was written");
        let mut moves = vec![moved("c", "2", "commit: three")];
        moves.extend(before);
        assert_eq!(made(&moves, &mark), BTreeSet::from(["c".to_string()]));
        assert_eq!(
            made(&moves[..1], &mark),
            BTreeSet::new(),
            "git forgot the mark"
        );
        assert_eq!(super::mark(&record, "one"), None, "another session's");
    }

    #[test]
    fn the_ground_is_the_branch_below_and_what_came_in_from_the_side() {
        let made: BTreeSet<String> = ["m", "c"].map(String::from).into();
        let parents: BTreeMap<String, Vec<String>> = [("m", vec!["c", "x"]), ("c", vec!["a"])]
            .map(|(commit, parents)| {
                (
                    commit.to_string(),
                    parents.into_iter().map(String::from).collect(),
                )
            })
            .into();
        let under = ground("m", &made, &parents).expect("the session made m");
        assert_eq!(under.from.as_deref(), Some("a"));
        assert_eq!(under.brought, ["x"]);
        assert_eq!(ground("a", &made, &parents), None);
    }
}
