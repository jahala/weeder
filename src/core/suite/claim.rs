//! The claims a test file makes, and which claim answers for which.
//!
//! A claim is one line that asserts, weighed by how many cases run it. T2 asks
//! which claims left and were not made again; T1 asks how much a case that
//! followed its function into another file still asserts. Both read this.

use crate::core::block::Block;
use crate::core::change::Side;
use crate::core::suite::cases::{nested_functions, Runs, Times};
use crate::core::suite::subject::{self, Subject};
use crate::core::suite::vocab::Suite;
use crate::core::syntax::Mask;

/// The assertions one side of a change makes, each with the line it is made
/// on, weighed the way T2 weighs a claim: once for every case a table runs it
/// for, and a helper the repository names counted among them. T1 asks this
/// when it weighs a case that followed its function into another file.
pub(crate) fn weights(side: &Side, helpers: &[String]) -> Vec<(u32, usize)> {
    claims(side, helpers)
        .made
        .into_iter()
        .map(|claim| (claim.at, claim.weight))
        .collect()
}

/// One line of a test file that makes claims, as a move can be followed by it:
/// the case it sits in, the line it is written on, and how many claims it
/// makes, which is its assertions times the cases a table runs them for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Claim {
    pub(crate) case: String,
    pub(crate) line: String,
    pub(crate) weight: usize,
    /// The values the claim is about, where its line can be read for them.
    pub(crate) subjects: Vec<Subject>,
    /// The 1-based line it is made on, so the case it sits in can be asked
    /// what it calls.
    pub(crate) at: u32,
}

/// The claims one side of a file makes, and the ones among them a loop runs
/// over cases weeder cannot count. Those are counted once, which is the least
/// they can be, and they are kept apart so that a count resting on them is
/// never taken for the whole of what the file claims.
#[derive(Default)]
pub(crate) struct Said {
    pub(crate) made: Vec<Claim>,
    pub(crate) floors: Vec<Claim>,
    /// The values compared whole, each with the case that compares it.
    pub(crate) pinned: Vec<(String, Subject)>,
}

/// The claims on the left that nothing on the right answers for, each carrying
/// the part of its weight left unanswered.
pub(crate) fn unanswered(left: &[Claim], right: &[Claim]) -> Vec<Claim> {
    let lost: Vec<&Claim> = left.iter().collect();
    let made: Vec<&Claim> = right.iter().collect();
    answered(&lost, &made)
        .into_iter()
        .zip(left)
        .filter_map(|(found, claim)| {
            let answered = found
                .iter()
                .fold(0_usize, |sum, (_, amount)| sum.saturating_add(*amount));
            let weight = claim.weight.saturating_sub(answered);
            (weight > 0).then(|| Claim {
                weight,
                ..claim.clone()
            })
        })
        .collect()
}

/// Each claim on the left with the claims on the right that answer for it, and
/// how much of it each one answers for, no claim on the right spoken for more
/// often than it is made. A claim's twin is paired first, the identical line in
/// the same case about the same values, then the identical line in the same
/// case, then the identical line anywhere, then a rewritten one, so no claim is
/// credited with a partner another claim has the better claim to. A suite that
/// writes one check in every case, or one check twice in a case about two
/// values, would otherwise pair a check that went with a copy that stayed, and
/// the claim read as lost would be one that is still there.
pub(crate) fn answered(left: &[&Claim], right: &[&Claim]) -> Vec<Vec<(usize, usize)>> {
    let mut found: Vec<Vec<(usize, usize)>> = vec![Vec::new(); left.len()];
    let mut owed: Vec<usize> = left.iter().map(|claim| claim.weight).collect();
    let mut free: Vec<usize> = right.iter().map(|claim| claim.weight).collect();
    for pass in [
        Pairing::Twin,
        Pairing::SameLineSameCase,
        Pairing::SameLine,
        Pairing::Answers,
    ] {
        for (index, claim) in left.iter().enumerate() {
            for (at, made) in right.iter().enumerate() {
                if owed[index] == 0 {
                    break;
                }
                let pairs = match pass {
                    Pairing::Twin => {
                        claim.line == made.line
                            && claim.case == made.case
                            && claim.subjects == made.subjects
                    }
                    Pairing::SameLineSameCase => claim.line == made.line && claim.case == made.case,
                    Pairing::SameLine => claim.line == made.line,
                    Pairing::Answers => answers(claim, made),
                };
                if free[at] == 0 || !pairs {
                    continue;
                }
                let amount = owed[index].min(free[at]);
                owed[index] -= amount;
                free[at] -= amount;
                found[index].push((at, amount));
            }
        }
    }
    found
}

/// The order claims are paired in, closest partner first.
#[derive(Clone, Copy)]
enum Pairing {
    Twin,
    SameLineSameCase,
    SameLine,
    Answers,
}

/// Whether a claim made elsewhere answers for one that left: the same line,
/// wherever it is now written, or the same case, however the line inside it was
/// rewritten on the way. A claim that sits in no case at all is followed by its
/// line alone, because a helper belongs to every case that calls it.
fn answers(left: &Claim, made: &Claim) -> bool {
    left.line == made.line || (!left.case.is_empty() && left.case == made.case)
}

/// The claims one side of a change makes, in the order the file makes them. A
/// line inside a table makes its claims once for every case the table runs it
/// for. A side that holds no tests makes none and is not read for any: every
/// changed file passes through here, and most of them are not tests.
pub(crate) fn claims(side: &Side, helpers: &[String]) -> Said {
    let mut said = Said::default();
    if !side.holds_tests() {
        return said;
    }
    let mask = side.mask();
    let suite = Suite::of(side.lang(), mask).counting(helpers);
    // The tables are read only once a line has made a claim, since most of the
    // files that pass through here make none.
    let mut runs: Option<(Runs, Vec<Block>)> = None;
    for line in 1..=mask.line_count() {
        let count = suite.assertions(mask, line);
        if count == 0 {
            continue;
        }
        let case = side.tests.case_at(line);
        let name = case.map_or("", |case| case.name.as_str());
        // A line that makes several claims is read for none of their subjects:
        // which value each one is about is not a question one line answers.
        let reading = (count == 1)
            .then(|| {
                subject::read(
                    side.lang(),
                    mask,
                    line,
                    case.map_or(1, |case| case.start_line),
                )
            })
            .flatten();
        if let Some(reading) = reading.as_ref().filter(|reading| reading.exact) {
            said.pinned.extend(
                reading
                    .subjects
                    .iter()
                    .map(|value| (name.to_string(), value.clone())),
            );
        }
        // A line weeder cannot read for its subject is a claim about nothing it
        // can name, and no subjects is exactly that: nothing covers it.
        let subjects = reading.map(|reading| reading.subjects).unwrap_or_default();
        let claim = |weight: usize| Claim {
            case: name.to_string(),
            line: written(mask, line),
            weight,
            subjects: subjects.clone(),
            at: line,
        };
        let (tables, nested) = runs.get_or_insert_with(|| {
            (
                Runs::of(side.lang(), mask),
                nested_functions(side.lang(), mask, &side.tests.units),
            )
        });
        // A claim in a function nested in the case runs as often as that
        // function is called, which nothing in the file counts.
        let called = nested
            .iter()
            .any(|block| block.first < line && line <= block.last);
        let times = if called {
            Times::Uncounted
        } else {
            tables.times(line)
        };
        match times {
            Times::Counted(0) => {}
            Times::Counted(times) => said.made.push(claim(count.saturating_mul(times))),
            Times::Uncounted => {
                said.made.push(claim(count));
                said.floors.push(claim(count));
            }
        }
    }
    said
}

/// A line as the program writes it: the whole of it apart from the comments,
/// with the spacing taken out, so a claim re-indented or wrapped on its way
/// into another file still reads as the claim that left.
fn written(mask: &Mask, line: u32) -> String {
    mask.outside_comments(line)
        .split_whitespace()
        .collect::<Vec<&str>>()
        .join(" ")
}
