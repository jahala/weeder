//! Which assertions a change loosened in place.
//!
//! T2 counts claims, so an equality that came back as a bound, a part or a mere
//! presence keeps the count and says less (#173). A rewritten line is loosened
//! where the old one compared a value whole and the new one, about the same
//! value in the same case, does not, and nothing else in the case still does.
//!
//! A rewrite that lands on the same claim in other words is left alone: a truth
//! written as `== true` before, an empty list asked for by its length, a field
//! read through a matcher that names it and its value. So is a comparison that
//! came back within a slack, which is how a float is compared at all, and T4
//! reads how much slack.

use crate::core::block;
use crate::core::change::{Replacement, Side};
use crate::core::classify::Lang;
use crate::core::names::{holds_word, names, parts};
use crate::core::suite::subject::{self, Reading, Subject};
use crate::core::suite::vocab::{slack, Suite};
use crate::core::syntax::is_identifier;

/// The word a matcher ends in when it checks what a double was called with.
const WITH: &str = "with";

/// The words that say what a matcher checks about a double is its calls.
const CALLED: &[&str] = &["called", "awaited"];

/// The words that say what is checked about a value is how much it holds.
const LENGTH: &[&str] = &["length", "len", "size", "count"];

/// The words that say a matcher sets a bound a value may rise above.
const MORE: &[&str] = &["greater", "more", "least"];

/// A value with nothing in it, as the languages write one.
const NOTHING: &[&str] = &["0", "[]", "{}", "()", "vec![]"];

/// The two sides of one test file, read for what each assertion holds.
pub(crate) struct Sides<'a> {
    before: &'a Side,
    after: &'a Side,
    was: Suite,
    now: Suite,
}

impl<'a> Sides<'a> {
    pub(crate) fn of(before: &'a Side, after: &'a Side) -> Sides<'a> {
        Sides {
            before,
            after,
            was: Suite::of(before.lang(), before.mask()),
            now: Suite::of(after.lang(), after.mask()),
        }
    }

    /// The value a rewritten line stopped holding whole, as written.
    pub(crate) fn loosened(&self, pair: &Replacement<'_>) -> Option<String> {
        if let Some(double) = self.stopped_saying_with_what(pair) {
            return Some(double);
        }
        let was = reading(self.before, &self.was, pair.old_line)?;
        let now = reading(self.after, &self.now, pair.new_line)?;
        if !was.exact || now.exact || self.gained_a_slack(pair) {
            return None;
        }
        let same_case = case(self.before, pair.old_line) == case(self.after, pair.new_line);
        let text = self.after.mask().outside_comments(now.line);
        let held = was.subjects.iter().find(|held| {
            (same_case || now.subjects.contains(held)) && says_less(held, &was, &now, &text)
        })?;
        if hold_to_nothing(&was, &now, &text, self.after.lang())
            || self.still_held(&held.written, &now)
        {
            return None;
        }
        Some(held.written.clone())
    }

    /// Whether another assertion of the case the new line sits in compares the
    /// same value whole.
    fn still_held(&self, held: &str, now: &Reading) -> bool {
        let (first, last) = self
            .after
            .tests
            .case_at(now.line)
            .map_or((1, self.after.mask().line_count()), |case| {
                (case.start_line, case.end_line)
            });
        let bound = now
            .subjects
            .first()
            .map(|subject| (&subject.bound, subject.binding));
        (first..=last)
            .filter(|line| *line != now.line)
            .filter_map(|line| reading(self.after, &self.now, line))
            .filter(|other| other.exact)
            .flat_map(|other| other.subjects)
            .any(|other| other.written == held && Some((&other.bound, other.binding)) == bound)
    }

    /// Whether the new line compares within a slack the old one did not have.
    fn gained_a_slack(&self, pair: &Replacement<'_>) -> bool {
        let slacks = |code: &str| {
            names(code)
                .iter()
                .flat_map(|name| name.segments.iter())
                .filter(|segment| slack(segment).is_some())
                .count()
        };
        slacks(&self.after.mask().code(pair.new_line))
            > slacks(&self.before.mask().code(pair.old_line))
    }

    /// The double a check stopped asking what it was called with, where the
    /// new line asks only whether it was, or how often.
    fn stopped_saying_with_what(&self, pair: &Replacement<'_>) -> Option<String> {
        let (out, was) = calls(self.before, pair.old_line)?;
        let (into, now) = calls(self.after, pair.new_line)?;
        let with = |words: &[String]| words.last().is_some_and(|word| word == WITH);
        (out == into && with(&was) && !with(&now)).then_some(out)
    }
}

/// Whether the new assertion is about a value the old one held whole, or about
/// what that value was read off, and says less of it.
fn says_less(held: &Subject, was: &Reading, now: &Reading, text: &str) -> bool {
    let Some(about) = now.subjects.first() else {
        return false;
    };
    let asked = now.truth.as_ref();
    if about.written == held.written || asked.is_some_and(|truth| truth.of == held.written) {
        // An absence that came back as anything else is a claim turned round.
        // A truth is held by a check that does not name it, and a function
        // handed what was expected may well compare it.
        return match asked {
            _ if was.against_absence => false,
            None => true,
            Some(_) => !was.against_a_word() && !expected_on(text, held, about, was),
        };
    }
    let read_off = held
        .written
        .strip_prefix(&about.written)
        .is_some_and(|rest| rest.starts_with(['.', '[']));
    read_off && !expected_on(text, held, about, was)
}

/// Whether both lines hold a value to having nothing in it, each in its own
/// words: `== []`, a length of nought, a call that asks whether it is empty.
fn hold_to_nothing(was: &Reading, now: &Reading, text: &str, lang: Lang) -> bool {
    let nothing = was
        .values
        .iter()
        .chain(was.subjects.iter().map(|subject| &subject.written))
        .any(|value| NOTHING.contains(&value.as_str()))
        || was.literals.iter().any(String::is_empty);
    let says = |text: &str, wanted: &[&str]| {
        names(text)
            .iter()
            .flat_map(|name| name.segments.iter())
            .any(|segment| holds_word(segment, wanted))
    };
    // No length is under nought, so only one of the two bounds on it says
    // anything. A Go condition is the failure, so there it is the other one.
    let bounded_from_below = match lang {
        Lang::Go => text.contains('<'),
        _ => text.contains('>') || says(text, MORE),
    };
    nothing
        && match &now.truth {
            Some(truth) => says(&truth.of, &["empty"]) != truth.turned,
            None => says(text, LENGTH) && writes(text, "0") && !bounded_from_below,
        }
}

/// Whether what the old assertion held its value to is still written on the new
/// line, outside the value itself.
fn expected_on(text: &str, held: &Subject, about: &Subject, was: &Reading) -> bool {
    let rest = text.split_whitespace().collect::<Vec<&str>>().join(" ");
    let rest = rest.replacen(&about.written, " ", 1);
    was.values
        .iter()
        .chain(was.literals.iter())
        .chain(
            was.subjects
                .iter()
                .filter(|subject| *subject != held)
                .map(|subject| &subject.written),
        )
        .filter(|expected| !expected.is_empty())
        .any(|expected| writes(&rest, expected))
}

/// Whether a line writes an expression as a whole, and never as the end or the
/// start of a longer word.
fn writes(text: &str, expression: &str) -> bool {
    text.match_indices(expression).any(|(at, found)| {
        !text[..at].chars().next_back().is_some_and(is_identifier)
            && !text[at + found.len()..]
                .chars()
                .next()
                .is_some_and(is_identifier)
    })
}

/// The case a line sits in, by name.
fn case(side: &Side, line: u32) -> &str {
    side.tests
        .case_at(line)
        .map_or("", |case| case.name.as_str())
}

/// What the assertion a line makes is about. A Go test asserts by failing under
/// an `if`, so the line that opens one is read through what it guards.
fn reading(side: &Side, suite: &Suite, line: u32) -> Option<Reading> {
    let mask = side.mask();
    let floor = side.tests.case_at(line).map_or(1, |case| case.start_line);
    let read = |at: u32| {
        (suite.assertions(mask, at) == 1)
            .then(|| subject::read(side.lang(), mask, at, floor))
            .flatten()
    };
    if side.lang() != Lang::Go || suite.assertions(mask, line) > 0 {
        return read(line).filter(|reading| reading.line == line);
    }
    if !mask.code(line).contains("if ") {
        return None;
    }
    let last = block::block(Lang::Go, mask, line, 0)?.last;
    (line + 1..=last)
        .find_map(read)
        .filter(|reading| reading.line == line)
}

/// The double a line checks the calls of, everything the line writes before the
/// matcher, and the words the matcher is made of.
fn calls(side: &Side, line: u32) -> Option<(String, Vec<String>)> {
    let code = side.mask().code(line);
    let named = names(&code);
    let name = named.iter().find(|name| {
        name.is_called()
            && parts(name.last())
                .iter()
                .any(|word| CALLED.contains(&word.as_str()))
    })?;
    let matcher = name.last();
    let double = code[..name.end - matcher.len()]
        .trim()
        .trim_end_matches('.')
        .trim_start_matches("expect(")
        .trim_end_matches(')')
        .to_string();
    Some((double, parts(matcher)))
}
