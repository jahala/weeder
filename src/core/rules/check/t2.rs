//! T2, assertions were dropped from a changed test file.
//!
//! A case that is still there and no longer checks anything is a test in name
//! only: it runs, it passes, and it holds the code to nothing. T1 counts the
//! cases; this one counts what they claim.
//!
//! The count is taken from each side of the change whole, never from the diff
//! text, so an assertion moved between cases, rewritten around, or re-indented
//! still counts as one. What makes an assertion is the language's own
//! vocabulary, read off the code alone: the same words in a comment or inside a
//! string are talk about a test rather than a test. A helper the repository
//! names under `[tests] assertions` is part of that vocabulary in every
//! language, because a suite that asserts through its own `t` makes its claims
//! there and nowhere else.
//!
//! An assertion is made once for every case it runs for. Three written out and
//! one inside a table of the same three cases are the same three claims, so a
//! line inside a parametrized case, or a loop over a table the file writes
//! down, counts once per entry, and a table that loses a row loses a claim.
//! Where the file does not write the cases down, a loop over them runs its
//! claims some number of times weeder cannot read, and a change that puts a
//! claim under such a loop is one whose fall weeder cannot prove. It is not
//! let through in silence, because deleting the claims and adding such a loop
//! would then pass unread; it is reported as a warning, which is for the
//! person at the pull request, and it says the loss is unproven rather than
//! claiming it. A table weeder can count still blocks when it loses a row.
//!
//! A claim can also leave a file without leaving the suite. Splitting one test
//! file into two, or folding two into one, takes claims out of one file and
//! makes them in another, and both files are in the same diff: nothing is
//! claimed less afterwards. So the claims a file no longer makes are looked for
//! in the rest of the change, by the case they sat in and by the line they are
//! written on, either of which follows a move the other cannot: a case that
//! went to another file takes a rewritten line with it, and a case renamed on
//! the way still writes the same line. Each answer is spoken for once, so two
//! claims are never followed by one. A claim found there is not a claim dropped
//! and is not counted as one, and what is left over is what the finding
//! reports. A claim whose case moved with the function it tests, renamed and
//! rewritten on the way, keeps neither its case nor its line, so it is followed
//! by the function instead: each claim added in another test file to a case
//! that calls it pays for one that left, see [`moved`], and a shortfall is
//! still a claim dropped. Only when nothing was found anywhere does weeder say
//! the behaviour is held by nobody; where some claims moved, the finding names
//! the files they moved into, because a sentence a reader can disprove in one
//! click costs more than the finding is worth.
//!
//! A claim can also leave with the thing it was about. A flag taken out of the
//! product takes the checks on it along, and there is nothing left for them to
//! hold, so those are reported as a note that names the flag and stop nobody;
//! [`retired`] says what has to be true for that. A claim dropped beside them
//! is still a claim dropped, and is counted alone.
//!
//! A claim can also be made stronger rather than kept. Three loose claims on
//! one value, that it contains this, that and the other, replaced by one claim
//! that the value equals the whole of what it should be, are not two claims
//! lost: the one says everything the three said. So a claim that left is not
//! counted where the other side compares the same value whole, in the same
//! case and with the same thing bound to it, or the value it was read off;
//! see [`subject`]. An exact claim on something else, the value's length,
//! covers nothing, and a claim that leaves with no exact one beside it is a
//! claim dropped.

use crate::core::change::Change;
use crate::core::finding::{Detection, Level, Message, Region, Stamp, Tally};
use crate::core::prose::{counted, quoted};
use crate::core::rules::check::Judgement;
use crate::core::suite::claim::{answered, claims, unanswered, Claim, Said};
use crate::core::suite::moved::{self, Ledger, Offer};
use crate::core::suite::retired::Retired;
use crate::core::suite::vocab::Suite;
use std::collections::{BTreeMap, BTreeSet};

pub fn evaluate(judged: &Judgement) -> Vec<Detection> {
    let changes = judged.changes;
    // A file's claims are read once and asked two questions: what this file no
    // longer claims, and what every other file in the change claims now.
    let helpers = &judged.config.test_assertions;
    let read: Vec<Made> = changes.iter().map(|change| made(change, helpers)).collect();
    let arrived = arrivals(changes, &read);
    // What the moves already followed took from each arrival, so the claims
    // left over are paid for only out of what nothing has spoken for yet.
    let mut spent = vec![0_usize; arrived.len()];
    let falls: Vec<Option<Fall>> = changes
        .iter()
        .zip(&read)
        .map(|(change, made)| dropped(change, made, &arrived, &mut spent))
        .collect();
    // The claims no case and no line followed may have followed the function
    // they were about. That is read only where a file still owes claims, since
    // most changes leave none stranded.
    let mut trail: Option<(BTreeSet<String>, Ledger)> = None;
    let mut retired: Option<Retired> = None;
    let mut found = Vec::new();
    for (change, fall) in changes.iter().zip(falls) {
        let Some(mut fall) = fall else {
            continue;
        };
        if fall.remaining > 0 && !fall.stranded.is_empty() {
            let (rehomed, ledger) = trail.get_or_insert_with(|| {
                let rehomed = moved::functions_that_moved(changes);
                let ledger = offers(changes, &arrived, &spent, &rehomed);
                (rehomed, ledger)
            });
            fall.follow_calls(change, rehomed, ledger);
        }
        if fall.remaining > 0 && !fall.stranded.is_empty() {
            fall.let_go(
                retired.get_or_insert_with(|| Retired::of(changes).gone_from(judged.elsewhere)),
            );
        }
        if fall.remaining > 0 {
            found.push(fall.finding(change));
        } else if fall.gone.count > 0 {
            found.push(fall.farewell(change));
        }
    }
    found
}

/// The names the change took out of production, where a test file in it gave up
/// a line that asserts. Before a claim on one of them is let go, the face asks
/// the files the change left alone whether they still say it.
#[must_use]
pub fn names_in_question(changes: &[Change], helpers: &[String]) -> Retired {
    let gave_up = changes
        .iter()
        .filter(|change| change.before.holds_tests())
        .any(|change| {
            let mask = change.before.mask();
            let suite = Suite::of(change.before.lang(), mask).counting(helpers);
            change
                .removed()
                .any(|(line, _)| suite.assertions(mask, line) > 0)
        });
    if gave_up {
        Retired::of(changes)
    } else {
        Retired::default()
    }
}

/// A claim a file in this change did not make before it and makes now, and the
/// change it arrived in.
#[derive(Debug, Clone)]
struct Arrival {
    path: String,
    claim: Claim,
    change: usize,
}

/// A file that makes fewer claims than it did, before the claims nothing
/// followed are offered to the function they were about.
struct Fall {
    path: String,
    before: usize,
    after: usize,
    remaining: usize,
    moved: Followed,
    /// The claims that left and that no case and no line followed, each with
    /// the part of its weight still owed.
    stranded: Vec<Claim>,
    /// Whether some of those were answered for after all, so that the stranded
    /// are no longer the claims that are gone.
    answered: bool,
    /// The claims that left with what they were about, and the names of it.
    gone: Followed,
    unproven: bool,
}

impl Fall {
    /// Sets aside the claims about what the change took out of production. No
    /// more is left owing than the claims about something else come to, and no
    /// less, so a loss beside a removal is still the loss it was.
    fn let_go(&mut self, retired: &Retired) {
        let mut owed: usize = 0;
        for claim in &self.stranded {
            match retired.held_by(claim) {
                Some(name) => {
                    self.gone.count = self.gone.count.saturating_add(claim.weight);
                    self.gone.into.insert(name);
                }
                None => owed = owed.saturating_add(claim.weight),
            }
        }
        if self.gone.count > 0 {
            self.answered = true;
            self.remaining = self.remaining.min(owed);
        }
    }

    /// The note for a file whose lost claims all left with what they held.
    fn farewell(&self, change: &Change) -> Detection {
        Detection {
            stamp: Stamp::Override(Level::Note),
            message: Message {
                what: format!(
                    "{} went out of this file with {}, which the same change took out of production: it made {} and now makes {}.",
                    counted(self.gone.count, "assertion"),
                    quoted(&self.gone.into),
                    self.before,
                    self.after
                ),
                why: "a check on something that no longer exists has nothing left to hold, so what shrank is the product and its suite together.".to_string(),
                next: "read the removal: if the behaviour lives on under another name, check it again there.".to_string(),
            },
            ..self.finding(change)
        }
    }

    /// Pays for the stranded claims out of the claims added in other test
    /// files to cases that call the function the stranded claim's case called.
    /// What is paid is a claim that moved; what is not is still dropped.
    fn follow_calls(&mut self, change: &Change, rehomed: &BTreeSet<String>, ledger: &mut Ledger) {
        // A case is read for what it calls once, however many claims it made.
        let mut read: BTreeMap<u32, BTreeSet<String>> = BTreeMap::new();
        for claim in &self.stranded {
            if self.remaining == 0 {
                break;
            }
            let Some(case) = change.before.tests.case_at(claim.at) else {
                continue;
            };
            let calls = read
                .entry(case.start_line)
                .or_insert_with(|| moved::exercised(&change.before, case, rehomed));
            let paid = ledger.pay(&self.path, calls, claim.weight.min(self.remaining));
            self.answered |= paid.amount > 0;
            self.remaining -= paid.amount;
            self.moved.count = self.moved.count.saturating_add(paid.amount);
            self.moved.into.extend(paid.from);
        }
    }

    fn finding(&self, change: &Change) -> Detection {
        let mut found = finding(
            &self.path,
            change,
            self.before,
            self.after,
            self.remaining,
            &self.moved,
        );
        if self.unproven {
            found.stamp = Stamp::Override(Level::Warn);
            found.message = uncounted(self.before, self.after, self.remaining, &self.moved);
        } else {
            found.tally = self.tally(change);
        }
        found
    }

    /// The tests the lost claims were made in, by name, where every one of
    /// those tests is gone from the file as well. A claim that left a test
    /// that stayed is a loss of its own and has no test to be told with.
    fn tally(&self, change: &Change) -> Option<Tally> {
        let stays = |name: &str| change.after.tests.cases().any(|case| case.name == name);
        let tests: Option<BTreeSet<String>> = self
            .stranded
            .iter()
            .map(|claim| {
                let case = change.before.tests.case_at(claim.at)?;
                (!case.name.is_empty() && !stays(&case.name)).then(|| case.name.clone())
            })
            .collect();
        let tests = tests.filter(|tests| !tests.is_empty() && !self.answered)?;
        Some(Tally {
            opening: format!("the assertions of {} went out of", quoted(&tests)),
            of: tests,
        })
    }
}

/// What every test file the change touched offers to pay for claims that
/// followed their function: each arrival still unspent, in a case that calls
/// one of the functions the change moved.
fn offers(
    changes: &[Change],
    arrived: &[Arrival],
    spent: &[usize],
    rehomed: &BTreeSet<String>,
) -> Ledger {
    // A case is read for what it calls once, however many claims it makes.
    let mut read: BTreeMap<(usize, u32), BTreeSet<String>> = BTreeMap::new();
    let mut offers = Vec::new();
    for (arrival, spent) in arrived.iter().zip(spent) {
        let weight = arrival.claim.weight.saturating_sub(*spent);
        let Some(change) = changes.get(arrival.change) else {
            continue;
        };
        let side = &change.after;
        let Some(case) = side.tests.case_at(arrival.claim.at) else {
            continue;
        };
        let calls = read
            .entry((arrival.change, case.start_line))
            .or_insert_with(|| moved::exercised(side, case, rehomed));
        if weight > 0 && !calls.is_empty() {
            offers.push(Offer {
                path: arrival.path.clone(),
                calls: calls.clone(),
                weight,
            });
        }
    }
    Ledger::new(offers)
}

/// The claims one changed file makes on each side of the change.
struct Made {
    before: Said,
    after: Said,
}

/// Where the claims a file lost turned up, and how many of them did.
struct Followed {
    count: usize,
    into: BTreeSet<String>,
}

/// What the change did to this file's assertions, where it did anything.
fn dropped(change: &Change, made: &Made, arrived: &[Arrival], spent: &mut [usize]) -> Option<Fall> {
    let path = change.diff.new_path.as_deref()?;
    // A file the change took away took its assertions with it, and that is T1's
    // finding to make: one deletion, one finding.
    if change.is_deletion() || !change.before.holds_tests() || !change.after.holds_tests() {
        return None;
    }
    let before = total(&made.before.made);
    let after = total(&made.after.made);
    if after >= before {
        return None;
    }
    // A claim the change put under a loop whose cases weeder cannot count may
    // run as often as every claim that left, so the fall is one weeder cannot
    // prove, and a person has to read it. A loop that was there on both sides
    // takes nothing from the proof.
    let unproven = !unanswered(&made.after.floors, &made.before.floors).is_empty();
    // A claim the other side makes again, whole, says nothing less, and is
    // neither a claim dropped nor one to follow elsewhere. It is made again only
    // where every value it was about is compared whole again: a claim that held
    // one value to another is not said by a claim that holds a third to it.
    let (covered, lost): (Vec<Claim>, Vec<Claim>) = unanswered(&made.before.made, &made.after.made)
        .into_iter()
        .partition(|claim| {
            !claim.subjects.is_empty()
                && claim.subjects.iter().all(|value| {
                    made.after
                        .pinned
                        .iter()
                        .any(|(case, pinned)| *case == claim.case && pinned.covers(value))
                })
        });
    let (moved, stranded) = followed(&lost, arrived, path, spent);
    let remaining = (before - after)
        .saturating_sub(moved.count)
        .saturating_sub(total(&covered));
    (remaining > 0).then(|| Fall {
        path: path.to_string(),
        before,
        after,
        remaining,
        moved,
        stranded,
        answered: false,
        gone: Followed {
            count: 0,
            into: BTreeSet::new(),
        },
        unproven,
    })
}

/// What T2 says where the claims it cannot find may be running under a loop
/// over cases the file does not write down: the fall as written, and why only
/// a person can say whether anything was lost.
fn uncounted(before: usize, after: usize, remaining: usize, moved: &Followed) -> Message {
    let went = if moved.count == 0 {
        String::new()
    } else {
        format!(
            ", {} moved to {}",
            counted(moved.count, "assertion"),
            quoted(&moved.into)
        )
    };
    Message {
        what: format!(
            "{} went out of this file as written{went}: it made {before} and now writes {after}, and the rest now run under a loop over cases weeder cannot count.",
            counted(remaining, "assertion")
        ),
        why: "the loop may run every claim that left or none of them, and only running it or reading it says which, so weeder cannot tell a suite that got shorter from one that stopped checking.".to_string(),
        next: "read the loop and the cases it runs over; if the claims are gone, put them back, and if they are there, write the cases down where weeder can count them.".to_string(),
    }
}

/// Both sides of one changed file, read for the claims they make, with the
/// helpers the repository names counted among them.
fn made(change: &Change, helpers: &[String]) -> Made {
    Made {
        before: claims(&change.before, helpers),
        after: claims(&change.after, helpers),
    }
}

/// How many claims a set of lines makes between them.
fn total(claims: &[Claim]) -> usize {
    claims
        .iter()
        .fold(0, |sum, claim| sum.saturating_add(claim.weight))
}

/// Every claim that arrived in a test file this change touched. A claim the
/// file already made is not an arrival, so a file left alone offers nowhere for
/// a dropped claim to have gone.
fn arrivals(changes: &[Change], read: &[Made]) -> Vec<Arrival> {
    let mut found = Vec::new();
    for (index, (change, made)) in changes.iter().zip(read).enumerate() {
        let Some(path) = change.diff.new_path.as_deref() else {
            continue;
        };
        if !change.after.holds_tests() {
            continue;
        }
        for claim in unanswered(&made.after.made, &made.before.made) {
            found.push(Arrival {
                path: path.to_string(),
                claim,
                change: index,
            });
        }
    }
    found
}

/// The claims a file lost that arrived somewhere else in the same change, the
/// files they arrived in, and the claims nothing followed, each with the part
/// of its weight left over. What each arrival answered for is added to
/// `spent`, indexed as `arrived` is.
fn followed(
    lost: &[Claim],
    arrived: &[Arrival],
    from: &str,
    spent: &mut [usize],
) -> (Followed, Vec<Claim>) {
    let elsewhere: Vec<usize> = arrived
        .iter()
        .enumerate()
        .filter(|(_, arrival)| arrival.path != from)
        .map(|(index, _)| index)
        .collect();
    let landed: Vec<&Claim> = elsewhere.iter().map(|at| &arrived[*at].claim).collect();
    let left: Vec<&Claim> = lost.iter().collect();
    let mut into = BTreeSet::new();
    let mut count: usize = 0;
    let mut stranded = Vec::new();
    for (claim, found) in lost.iter().zip(answered(&left, &landed)) {
        let mut taken: usize = 0;
        for (at, amount) in found {
            let arrival = elsewhere[at];
            taken = taken.saturating_add(amount);
            spent[arrival] = spent[arrival].saturating_add(amount);
            into.insert(arrived[arrival].path.clone());
        }
        count = count.saturating_add(taken);
        let weight = claim.weight.saturating_sub(taken);
        if weight > 0 {
            stranded.push(Claim {
                weight,
                ..claim.clone()
            });
        }
    }
    (Followed { count, into }, stranded)
}

fn finding(
    path: &str,
    change: &Change,
    before: usize,
    after: usize,
    remaining: usize,
    moved: &Followed,
) -> Detection {
    let message = if moved.count == 0 {
        Message {
            what: format!(
                "{} went out of this file: it made {before} and now makes {after}.",
                counted(remaining, "assertion")
            ),
            why: "a case that checks nothing passes whatever the code does, so the suite reports green over behaviour held by nobody.".to_string(),
            next: "put the checks back, or carry a `Weeder-allow: T2` trailer saying which claim stopped being worth making.".to_string(),
        }
    } else {
        Message {
            what: format!(
                "{} went out of this file and {} moved to {}: it made {before} and now makes {after}.",
                counted(remaining, "assertion"),
                counted(moved.count, "assertion"),
                quoted(&moved.into)
            ),
            why: "the claims that moved are still made where they landed; the ones left behind are made nowhere, so that much of the behaviour is unwatched.".to_string(),
            next: "make the rest again where they belong, or carry a `Weeder-allow: T2` trailer saying which claim stopped being worth making.".to_string(),
        }
    };
    Detection {
        stamp: Stamp::Rule,
        path: path.to_string(),
        region: change.first_edit().map(|line| Region {
            start_line: line,
            end_line: line,
        }),
        message,
        fix: None,
        tally: None,
    }
}
