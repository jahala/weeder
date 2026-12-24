//! The markers that take a case out of the run, or every other case.
//!
//! Each language spells them in its own grammar: a member on a declarator, a
//! decorator, an attribute, a method on the handle the runner passes in. They are
//! read off the code alone, so the same characters in a string or a comment say
//! nothing.

use crate::core::classify::Lang;
use crate::core::names::{names, Name};
use crate::core::syntax::{words, Mask, Word};

/// The functions that declare a test where the language spells one as a call.
/// A marker is one of these with a member on it, or one of them wearing the
/// prefix its runner reads as "off" or "only this one".
const DECLARATORS: &[&str] = &["it", "test", "describe", "context", "suite", "bench"];

/// The members that turn a declarator into a marker, and what each one does.
const MEMBERS: &[(&str, Effect)] = &[
    ("skip", Effect::Skipped),
    ("todo", Effect::Skipped),
    ("failing", Effect::Skipped),
    ("only", Effect::Focused),
];

/// The members that mean a marker on a declarator and something else on any
/// other object: `test.fail(` expects the case to fail, and `queue.fail(` is
/// the program's own.
const DECLARED_MEMBERS: &[&str] = &["fail", "fails", "fixme"];

/// The calls that abandon the Python case they are made in.
const PYTHON_ABANDONING: &[&str] = &["pytest.skip", "self.skipTest", "pytest.xfail"];

/// The marks that take out whatever carries them, however they are attached.
const PYTHON_MARKS: &[&str] = &["skip", "xfail"];

/// The letters a runner puts in front of a declarator instead of a member.
const PREFIXES: &[(char, Effect)] = &[('x', Effect::Skipped), ('f', Effect::Focused)];

/// The last segment of a decorator that takes a case out of the run.
const DECORATORS: &[&str] = &["skip", "skipif", "skipunless", "xfail", "expectedfailure"];

/// The attribute that leaves a test compiled and unrun.
const ATTRIBUTE: &str = "ignore";

/// The method on the testing handle that abandons the case it is called in.
const HANDLE_METHOD: &str = "Skip";

/// What a marker does to the run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Effect {
    Skipped,
    Focused,
}

/// The marker an added line carries, read from the code alone.
pub(crate) fn marker(lang: Lang, mask: &Mask, line: u32) -> Option<Marker> {
    let code = mask.code(line);
    match lang {
        Lang::TypeScript | Lang::JavaScript => {
            called_marker(&code, !mask.literals(line).trim().is_empty())
        }
        Lang::Python => decorator_marker(&code)
            .or_else(|| mark_marker(&code))
            .or_else(|| abandoning_marker(mask, line)),
        Lang::Rust => attribute_marker(&code),
        Lang::Go => handle_marker(&code),
        Lang::Bash | Lang::Other => None,
    }
}

/// A declarator with a marker on it, `it.skip(`, `describe.only(`, or one
/// written with the prefix that does the same thing, `xit(`, `fdescribe(`.
///
/// The prefixed form is a declarator, so it is only read as one where the line
/// also carries the title a declarator is given. Without that, `fit(points)` is
/// a function with an unlucky name.
fn called_marker(code: &str, titled: bool) -> Option<Marker> {
    if let Some(name) = names(code).iter().find(|name| is_declared_member(name)) {
        return Some(Marker::new(format!(".{}", name.last()), Effect::Skipped));
    }
    for word in words(code) {
        if word.is_member() && word.is_called() {
            if let Some((_, effect)) = MEMBERS.iter().find(|(name, _)| *name == word.text) {
                return Some(Marker::new(format!(".{}", word.text), *effect));
            }
        }
        if !titled || !word.is_called() || word.is_member() {
            continue;
        }
        let mut letters = word.text.chars();
        let Some(first) = letters.next() else {
            continue;
        };
        let rest: String = letters.collect();
        if !DECLARATORS.contains(&rest.as_str()) {
            continue;
        }
        if let Some((_, effect)) = PREFIXES.iter().find(|(letter, _)| *letter == first) {
            return Some(Marker::new(word.text.to_string(), *effect));
        }
    }
    None
}

/// The declarators that declare a case rather than a suite.
const CASE_DECLARATORS: &[&str] = &["it", "test", "specify"];

/// Whether a line of TypeScript or JavaScript declares a case with a marker on
/// it, `it.skip(`, `test.todo(`, `xit(`. The reader counts a case by the bare
/// declarator alone, so a case turned off reads to it as a case gone; T1 asks
/// this to count it as the case it still is (#74), and the marker stays this
/// rule's finding.
#[must_use]
pub fn declares_a_marked_case(code: &str, titled: bool) -> bool {
    let spoken: Vec<Word<'_>> = words(code).collect();
    spoken
        .iter()
        .zip(spoken.iter().skip(1))
        .any(|(first, second)| {
            CASE_DECLARATORS.contains(&first.text)
                && !first.is_member()
                && second.is_member()
                && second.is_called()
                && MEMBERS.iter().any(|(name, _)| *name == second.text)
        })
        || names(code).iter().any(|name| {
            is_declared_member(name)
                && name
                    .segments
                    .first()
                    .is_some_and(|root| CASE_DECLARATORS.contains(root))
        })
        || (titled
            && spoken.iter().any(|word| {
                word.is_called()
                    && !word.is_member()
                    && word.text.len() > 1
                    && PREFIXES
                        .iter()
                        .any(|(letter, _)| word.text.starts_with(*letter))
                    && CASE_DECLARATORS.contains(&&word.text[1..])
            }))
}

/// Whether a name is a declarator called through a member that expects the case
/// to fail or sets it aside: `it.fails(`, `test.concurrent.fixme(`.
fn is_declared_member(name: &Name<'_>) -> bool {
    name.is_called()
        && name.segments.len() > 1
        && DECLARED_MEMBERS.contains(&name.last())
        && name
            .segments
            .first()
            .is_some_and(|root| DECLARATORS.contains(root))
}

/// A mark that takes out the module, the class or the row it is given to,
/// written as a value and not as a decorator: `pytestmark = pytest.mark.skip`.
fn mark_marker(code: &str) -> Option<Marker> {
    if code.trim_start().starts_with('@') {
        return None;
    }
    names(code)
        .iter()
        .find(|name| name.receiver() == Some("mark") && PYTHON_MARKS.contains(&name.last()))
        .map(|name| Marker::new(name.text.to_string(), Effect::Skipped))
}

/// A call that abandons the case, made whatever the machine is. One made under
/// a condition is a case that runs wherever the condition does not hold.
fn abandoning_marker(mask: &Mask, line: u32) -> Option<Marker> {
    let code = mask.code(line);
    let spoken = names(&code);
    let called = spoken.first().filter(|name| {
        name.is_called()
            && PYTHON_ABANDONING.contains(&name.text)
            && code[..name.start].trim().is_empty()
    })?;
    let indent = |code: &str| code.len() - code.trim_start().len();
    let opened = (1..line).rev().find_map(|above| {
        let opening = mask.code(above).into_owned();
        (!opening.trim().is_empty() && indent(&opening) < indent(&code)).then_some(opening)
    });
    // A signature written over several lines closes on a line of its own.
    let unconditional = opened.is_none_or(|opening| {
        ["def ", "async def ", ")"]
            .iter()
            .any(|start| opening.trim_start().starts_with(start))
    });
    unconditional.then(|| Marker::new(format!("{}()", called.text), Effect::Skipped))
}

/// A decorator that takes the case out of the run, whichever module it came
/// from: the last segment of the name is what decides.
fn decorator_marker(code: &str) -> Option<Marker> {
    let name = code.trim().strip_prefix('@')?;
    let path = name
        .split(|character: char| character == '(' || character.is_whitespace())
        .next()
        .unwrap_or(name);
    let last = path.rsplit('.').next().unwrap_or(path).to_ascii_lowercase();
    DECORATORS
        .contains(&last.as_str())
        .then(|| Marker::new(format!("@{path}"), Effect::Skipped))
}

/// The attribute that compiles a test and does not run it.
fn attribute_marker(code: &str) -> Option<Marker> {
    let inside = code.trim().strip_prefix("#[")?;
    let path = inside
        .split(|character: char| {
            matches!(character, ']' | '(' | '=' | ',') || character.is_whitespace()
        })
        .next()
        .unwrap_or(inside);
    (path.rsplit("::").next().unwrap_or(path) == ATTRIBUTE)
        .then(|| Marker::new(format!("#[{ATTRIBUTE}]"), Effect::Skipped))
}

/// A call to the testing handle's own way of abandoning a case.
fn handle_marker(code: &str) -> Option<Marker> {
    words(code).find_map(|word| {
        (word.is_member() && word.is_called() && word.text.starts_with(HANDLE_METHOD))
            .then(|| Marker::new(format!(".{}", word.text), Effect::Skipped))
    })
}

/// A marker as it will be quoted back to the reader.
pub(crate) struct Marker {
    pub(crate) written: String,
    pub(crate) effect: Effect,
}

impl Marker {
    pub(crate) fn new(written: String, effect: Effect) -> Marker {
        Marker { written, effect }
    }
}
