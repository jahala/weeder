//! T6, an assertion was weakened.
//!
//! Two questions of one rewritten line. The first is about a failure.
//!
//! "It fails" is the weakest claim a test can make about a failure. The strong
//! ones name the kind and quote the message, and both are one edit away from
//! being dropped: the case still fails when the code is broken in some other
//! way, and passes when it is broken in the way that mattered.
//!
//! The finding is a pair, the line that went out against the line that came in.
//! Both have to be about a failure at all, and what they claim is read as a set
//! of qualifiers: the error kinds they name, and the messages they match on. A
//! pair that lost qualifiers and gained none was weakened. A pair that gained
//! any is a different claim, a kind swapped for another kind, a message
//! rewritten, and weeder leaves it alone rather than guessing which is narrower.
//!
//! The second is about any other value: an equality that came back as a bound, a
//! part or a mere presence keeps T2's count and holds less.
//! `core::suite::weaker` says what counts as less.

use crate::core::change::Replacement;
use crate::core::classify::FileKind;
use crate::core::finding::{Detection, Message, Region, Stamp};
use crate::core::rules::check::Judgement;
use crate::core::suite::vocab::{failure_qualifiers, mentions_failure};
use crate::core::suite::weaker::Sides;
use crate::core::syntax::Mask;

pub fn evaluate(judged: &Judgement) -> Vec<Detection> {
    let changes = judged.changes;
    let mut findings = Vec::new();
    for change in changes {
        let Some(path) = change.diff.new_path.as_deref() else {
            continue;
        };
        if !change.after.holds_tests() {
            continue;
        }
        let before = change.before.mask();
        let after = change.after.mask();
        let sides = Sides::of(&change.before, &change.after);
        // A line that only moved, re-indented into a block, is no rewrite: it
        // is set aside before the rest are paired by place.
        for pair in change.runs().iter().flat_map(|run| run.rewritten().pairs()) {
            // A file with its tests beside its code is a test file only inside
            // its cases.
            if !change.after.is(FileKind::Test)
                && change.after.tests.case_at(pair.new_line).is_none()
            {
                continue;
            }
            let found = match failure(before, after, &pair) {
                Failure::Weakened(lost) => stopped_naming(&lost),
                Failure::Rewritten => continue,
                Failure::Untouched => match sides.loosened(&pair) {
                    Some(value) => stopped_holding(&value),
                    None => continue,
                },
            };
            findings.push(finding(path, pair.new_line, found));
        }
    }
    findings
}

/// What a rewritten line did to what it claims about a failure.
enum Failure {
    /// It names less of it than it did.
    Weakened(Vec<String>),
    /// It makes a different claim about it, neither narrower nor wider.
    Rewritten,
    /// It says of it what it said before, or is about no failure at all.
    Untouched,
}

fn failure(before: &Mask, after: &Mask, pair: &Replacement<'_>) -> Failure {
    let out = before.code(pair.old_line);
    let into = after.code(pair.new_line);
    if !mentions_failure(&out) || !mentions_failure(&into) {
        return Failure::Untouched;
    }
    let was = failure_qualifiers(before, pair.old_line);
    let now = failure_qualifiers(after, pair.new_line);
    // A pair that gained a qualifier made a different claim, not a weaker one.
    if now.difference(&was).next().is_some() {
        return Failure::Rewritten;
    }
    let lost: Vec<String> = was.difference(&now).cloned().collect();
    if lost.is_empty() {
        Failure::Untouched
    } else {
        Failure::Weakened(lost)
    }
}

fn stopped_naming(lost: &[String]) -> Message {
    let named = lost
        .iter()
        .map(|qualifier| format!("`{qualifier}`"))
        .collect::<Vec<String>>()
        .join(", ");
    Message {
        what: format!("an assertion on a failure stopped naming {named}."),
        why: "a case that accepts any failure passes on the failure nobody meant, including the one the next change introduces.".to_string(),
        next: "name the error the code raises again, or write why any failure will do in a `Weeder-allow: T6` trailer.".to_string(),
    }
}

fn stopped_holding(value: &str) -> Message {
    Message {
        what: format!("an assertion on `{value}` was rewritten to accept more than the one value it held it to."),
        why: "the case still counts as a check and passes on wrong answers it used to catch.".to_string(),
        next: "hold it to the value the code should give, or write why more than one will do in a `Weeder-allow: T6` trailer.".to_string(),
    }
}

fn finding(path: &str, line: u32, message: Message) -> Detection {
    Detection {
        stamp: Stamp::Rule,
        path: path.to_string(),
        region: Some(Region {
            start_line: line,
            end_line: line,
        }),
        message,
        fix: None,
        tally: None,
    }
}
