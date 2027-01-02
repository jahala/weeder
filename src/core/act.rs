//! One act, told once.
//!
//! A change that takes the same test out of a hundred files does one thing, and
//! a hundred findings that say so bury the one thing beside it. So findings that
//! tell one act become one finding that counts the places and names every one.
//!
//! Two findings tell one act where one sentence is true of both: the same rule,
//! at the same level, under the same allowance or under none, says the same
//! words. The words are weeder's own and already name what was done, which
//! marker, which checker, which recording's code, so two acts that differ say
//! different words and stay two findings. Where a rule's words count something in
//! one file, the tests it lost or the lines a checker was waved past, the count
//! is the file's and the act is what was counted, so those findings are one act
//! where that is the same by name. And where
//! two rules find the same tests gone from one file, the cases and the claims
//! that went with them, that is one act as well, told by the rule that names
//! the more of it.
//!
//! Nothing is decided here. The levels are settled and the allowances read
//! before an act is told, so whatever blocked still does: an allowance written
//! for one of two rules leaves the other speaking, and one written beside a
//! line takes that place out of the act and no other. Each finding an act is
//! made of stays whole inside it, for a report that wants the parts.

use std::collections::{BTreeMap, BTreeSet};

use crate::core::finding::{Finding, Level, Tally};
use crate::core::prose::counted;
use crate::core::suppress::SuppressionSource;

/// The findings with each act told once, in the order the acts first appear.
#[must_use]
pub fn told_once(findings: Vec<Finding>) -> Vec<Finding> {
    let mut acts: Vec<Vec<Finding>> = Vec::new();
    let mut known: BTreeMap<Act, usize> = BTreeMap::new();
    for place in joined(findings) {
        let act = act(&place[0]);
        match known.get(&act) {
            Some(at) => acts[*at].extend(place),
            None => {
                known.insert(act, acts.len());
                acts.push(place);
            }
        }
    }
    acts.into_iter().filter_map(told).collect()
}

/// How a finding stands: its level, and the allowance written for it. Two that
/// stand differently are two things to a reader, whatever they say.
type Standing = (u8, Option<(String, String, bool, Option<u8>)>);

/// What two findings of one act share.
type Act = (String, Standing, Vec<String>);

fn act(finding: &Finding) -> Act {
    let message = &finding.message;
    let mut words = match &finding.tally {
        Some(tally) => tally.of.iter().cloned().collect(),
        None => vec![message.what.clone()],
    };
    words.extend([message.why.clone(), message.next.clone()]);
    words.extend(finding.fix.iter().map(|fix| fix.description.clone()));
    (finding.rule.clone(), standing(finding), words)
}

fn standing(finding: &Finding) -> Standing {
    let allowance = finding.suppressed.as_ref().map(|written| {
        (
            written.rule.clone(),
            written.reason.clone(),
            written.source == SuppressionSource::CommitTrailer,
            written.original_level.map(loudness),
        )
    });
    (loudness(finding.level), allowance)
}

fn loudness(level: Level) -> u8 {
    match level {
        Level::Block => 2,
        Level::Warn => 1,
        Level::Note => 0,
    }
}

/// The findings, those that find the same tests gone from one file put
/// together behind the one that names the most of them.
fn joined(findings: Vec<Finding>) -> Vec<Vec<Finding>> {
    let mut places: Vec<Vec<Finding>> = Vec::new();
    let mut losses: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for finding in findings {
        let Some(tally) = &finding.tally else {
            places.push(vec![finding]);
            continue;
        };
        let here = losses.entry(finding.path.clone()).or_default();
        let same = here.iter().copied().find(|at| {
            let other = &places[*at][0];
            standing_apart_from_the_rule(other) == standing_apart_from_the_rule(&finding)
                && other
                    .tally
                    .as_ref()
                    .is_some_and(|held| held.of.is_superset(&tally.of))
        });
        match same {
            Some(at) => places[at].push(finding),
            None => {
                here.push(places.len());
                places.push(vec![finding]);
            }
        }
    }
    places
}

/// How a finding stands beside one of another rule: an allowance names its
/// rule, so two rules allowed by one person for one reason stand alike.
fn standing_apart_from_the_rule(finding: &Finding) -> Standing {
    let (level, allowance) = standing(finding);
    let allowance =
        allowance.map(|(_, reason, source, original)| (String::new(), reason, source, original));
    (level, allowance)
}

/// One act as the finding that tells it. An act of one finding is that finding,
/// word for word.
fn told(mut act: Vec<Finding>) -> Option<Finding> {
    let speaks = act.first()?.rule.clone();
    // The rule that tells the act comes first at each place it was done.
    act.sort_by(|left, right| key(left, &speaks).cmp(&key(right, &speaks)));
    let mut finding = act.first()?.clone();
    if act.len() == 1 {
        return Some(finding);
    }
    finding.message.what = what(&act);
    finding.together = act;
    let rules = finding.rules();
    if let ([_, _, ..], false) = (rules.as_slice(), finding.level == Level::Note) {
        let next = clause(&finding.message.next);
        finding.message.next = format!(
            "{next}; {} each found this, so allowing it takes a trailer for each.",
            rules.join(" and ")
        );
    }
    Some(finding)
}

fn key<'a>(finding: &'a Finding, speaks: &str) -> (&'a str, u32, bool, &'a str) {
    (
        &finding.path,
        finding
            .region
            .as_ref()
            .map_or(0, |region| region.start_line),
        finding.rule != speaks,
        &finding.rule,
    )
}

/// What an act says: the tests that went and from how many files, or the words
/// every place shares and how many places those are. An act done in one place
/// says what each rule found there. It is one sentence however many it tells,
/// as what a single finding says is.
fn what(act: &[Finding]) -> String {
    let files: BTreeSet<&str> = act.iter().map(|one| one.path.as_str()).collect();
    let places: BTreeSet<(&str, u32)> = act
        .iter()
        .map(|one| {
            let line = one.region.as_ref().map_or(0, |region| region.start_line);
            (one.path.as_str(), line)
        })
        .collect();
    let mut said: Vec<&str> = Vec::new();
    for one in act {
        let what = clause(&one.message.what);
        if !said.contains(&what) {
            said.push(what);
        }
    }
    match &act[0].tally {
        Some(Tally { opening, .. }) if files.len() > 1 => {
            format!("{opening} {}.", counted(files.len(), "file"))
        }
        _ if said.len() == 1 && places.len() > 1 => {
            format!("{} ({} places).", said[0], places.len())
        }
        _ => format!("{}.", said.join("; ")),
    }
}

/// A sentence without the stop that ends it, so that more can be said in it.
fn clause(sentence: &str) -> &str {
    sentence.trim().trim_end_matches('.')
}
