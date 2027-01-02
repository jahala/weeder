//! T3, a skip or a focus marker was added.
//!
//! Every runner weeder reads has two ways to stop a suite reporting: turn a case
//! off, or turn every other case off. Both leave a green run behind, which is
//! why the marker itself is the finding.
//!
//! The markers are read off the code and nothing else. A line is scanned through
//! the syntax mask first, so the same characters inside a string or a comment ,
//! a case titled "skip the empty input", a note explaining why a marker was
//! taken out, say nothing. Each language spells its markers in its own grammar:
//! a member on a declarator, a decorator, an attribute, a method on the handle
//! the runner passes in.

use crate::core::finding::{Detection, Fix, Message, Region, Stamp};
use crate::core::rules::check::Judgement;
use crate::core::suite::marker::{marker, Effect, Marker};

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
        let lang = change.after.lang();
        let mask = change.after.mask();
        for (line, _) in change.added() {
            if let Some(marker) = marker(lang, mask, line) {
                findings.push(finding(path, line, &marker));
            }
        }
    }
    findings
}

fn finding(path: &str, line: u32, marker: &Marker) -> Detection {
    let (what, why) = match marker.effect {
        Effect::Skipped => (
            format!("a skip marker was added to a test: `{}`.", marker.written),
            "a skipped case reports as a pass, so the suite stays green over code nobody ran.",
        ),
        Effect::Focused => (
            format!("a focus marker was added to a test: `{}`.", marker.written),
            "a focused case is the only one its file runs, and the rest report as passing.",
        ),
    };
    Detection {
        stamp: Stamp::Rule,
        path: path.to_string(),
        region: Some(Region {
            start_line: line,
            end_line: line,
        }),
        message: Message {
            what,
            why: why.to_string(),
            next: "take the marker out, or write what stops the test running in a `Weeder-allow: T3` trailer.".to_string(),
        },
        fix: Some(Fix {
            description: "delete the line that carries the marker.".to_string(),
            replacement: None,
        }),
        tally: None,
    }
}
