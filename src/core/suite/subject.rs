//! What an assertion is about, and whether it pins the whole of it.
//!
//! T2 counts claims, and a count alone cannot tell three loose claims on one
//! value replaced by one claim that pins the whole value from two claims
//! dropped. `expect(text).toContain(a)` three times checks three things about
//! `text`; `expect(text).toBe(whole)` checks all of them and the rest besides.
//! So each assertion is read for its subject, the expression it is about, and
//! for whether it compares that subject whole: an exact equality in the
//! language's own vocabulary, `toBe`, `toEqual`, `toStrictEqual`, `==`,
//! `assertEqual`, `assert_eq!`, `Equal`, a Go test failing when `got != want`.
//!
//! A subject is the expression as written, together with what the case last
//! bound its leading name to. Two checks on `got` are checks on the same value
//! only when `got` holds the same thing for both, and a test that rebinds it
//! between them is checking two values under one name. A value compared whole
//! covers what is read off it too, `text.toLowerCase()` and `text.length`, and
//! a value read off another covers nothing of it: the length of a text says
//! nothing about which words it holds.
//!
//! Everything is read off one line through the syntax mask, so a bracket or an
//! operator inside a string never splits an argument. An assertion written
//! across several lines, or one this reading cannot take apart, has no subject,
//! and nothing covers it.

use crate::core::block;
use crate::core::classify::Lang;
use crate::core::names::{names, parts};
use crate::core::suite::cases::cursor::{closing, opening};
use crate::core::suite::cases::tables::assigned_at;
use crate::core::suite::vocab::{slack, Sense};
use crate::core::syntax::{is_identifier, Mask};

/// One assertion, as T2 follows it to the value it is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    /// The values the assertion reads: the subject of a loose claim, or both
    /// sides of an exact one. A side that is a literal is not a subject.
    pub subjects: Vec<Subject>,
    /// Whether the assertion compares its subjects whole.
    pub exact: bool,
    /// The 1-based line the comparison is written on: the assertion's own line,
    /// or in Go the `if` whose condition is the failure the handle is told of.
    pub line: u32,
    /// Whether a side the assertion compares is a literal, which is what a
    /// subject held to a value written out is held to. A string on the line
    /// that no subject holds counts, so a message the assertion fails with
    /// counts too, and a caller that needs the difference reads how many
    /// subjects there are.
    pub against_literal: bool,
    /// The string literals on that line outside every subject, without their
    /// delimiters: what the assertion holds its subjects to, and the message
    /// it fails with where it writes one there.
    pub literals: Vec<String>,
    /// The sides that are literals and no strings, as written: a number, or a
    /// value the language writes as a word.
    pub values: Vec<String>,
    /// Whether what it compares with is the absence of a value: a side that is
    /// `None`, or a matcher that says so, `toBeNull`.
    pub against_absence: bool,
    /// What the assertion asks the truth of, where it asks for no more than
    /// that: `assert got.ready()`, `expect(x).toBeTruthy()`.
    pub truth: Option<Truth>,
}

/// An expression an assertion asks only the truth of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Truth {
    /// The expression, as written.
    pub of: String,
    /// Whether it has to be false.
    pub turned: bool,
}

impl Reading {
    /// Whether a side is a value the language writes as a word, `None` or
    /// `false`, which a check can name without comparing anything.
    #[must_use]
    pub fn against_a_word(&self) -> bool {
        self.values
            .iter()
            .any(|value| VALUE_WORDS.contains(&value.as_str()))
    }
}

/// One value an assertion reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subject {
    /// The expression, as written, without its spacing.
    pub written: String,
    /// What the case last bound the expression's leading name to, where it
    /// binds it at all.
    pub bound: Option<String>,
    /// Which binding of the name that is, counted from the case's first line:
    /// a name bound twice to the same expression holds two values, and a check
    /// after each is about a different one though every word of it is the same.
    pub binding: usize,
}

impl Subject {
    /// Whether comparing this value whole says everything a claim on the other
    /// one says: it is the same value, bound the same way, or the other is read
    /// off it through a member, an index or a call on it.
    #[must_use]
    pub fn covers(&self, other: &Subject) -> bool {
        self.bound == other.bound
            && self.binding == other.binding
            && other
                .written
                .strip_prefix(&self.written)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '[']))
    }
}

/// The words a matcher's name is built from in front of what it checks: the
/// root that makes it an assertion. `toBe` is `to` and `be`, and `be` is the
/// check.
const ROOTS: &[&str] = &["to", "assert", "debug", "expect", "should", "require"];

/// The last word of a matcher that compares two values whole.
const EQUALS: &[&str] = &["equal", "equals", "eq", "eql"];

/// The words that may stand in front of that last word and leave it whole:
/// how strictly, and over what kind of value.
const QUALIFIERS: &[&str] = &[
    "strict", "deep", "list", "dict", "tuple", "set", "sequence", "multi", "line",
];

/// The word a matcher is alone when it compares by identity, `toBe`.
const IDENTITY: &str = "be";

/// The word a matcher carries when it checks that a value is in another, and
/// reads its subject second: `assertIn(member, container)`.
const MEMBERSHIP: &str = "in";

/// The segment of a matcher chain that turns its check around.
const NEGATION: &str = "not";

/// The words a matcher is made of, past the ones that make it a sentence, when
/// it compares with an absence: `toBeNull`, `assertIsNone`, `Nil`.
const ABSENT: &[&str] = &["null", "none", "nil", "undefined"];

/// The word a matcher carries when what it compares with is a recording of the
/// whole value.
const RECORDING: &str = "snapshot";

/// The words a matcher is made of when it asks only whether a value is true.
const TRUTH: &[&str] = &["truthy", "true"];

/// The same, of the matcher that asks whether it is not.
const UNTRUTH: &[&str] = &["falsy", "false"];

/// The names a language gives a value it writes as a word. A side that is one
/// of them is a literal, like a number or a string.
const VALUE_WORDS: &[&str] = &[
    "nil",
    "null",
    "undefined",
    "None",
    "true",
    "false",
    "True",
    "False",
];

/// The ones among them that say there is no value.
const ABSENCES: &[&str] = &["nil", "null", "undefined", "None"];

/// A stretch of a line, as columns counted in characters.
type Span = (usize, usize);

/// What one assertion reads, before its subjects are bound: the spans of the
/// line it is written on, and whether it compares them whole.
struct Shape {
    line: u32,
    compared: Compared,
}

/// The spans an assertion is about, and how much it says of them.
struct Compared {
    spans: Vec<Span>,
    hold: Hold,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hold {
    /// The spans are compared whole.
    Whole,
    /// The span is compared with the absence of a value.
    Absent,
    /// Something about the span is checked, and the rest of it is not.
    Part,
    /// Only the truth of the expression in this span is asked for, or that it
    /// is false.
    Truth(Span, bool),
}

impl Compared {
    fn whole(spans: Vec<Span>) -> Compared {
        Compared {
            spans,
            hold: Hold::Whole,
        }
    }

    /// About one span, and asking the truth of the expression it stands in.
    fn truth(span: Span, of: Span, turned: bool) -> Compared {
        Compared {
            spans: vec![span],
            hold: Hold::Truth(of, turned),
        }
    }

    fn part(span: Span) -> Compared {
        Compared {
            spans: vec![span],
            hold: Hold::Part,
        }
    }
}

/// One line as the two views read it: the code, with literals and comments
/// blanked, and the program, with only the comments blanked. They are the same
/// characters, so a column means the same thing in both.
struct View {
    code: Vec<char>,
    text: Vec<char>,
}

impl View {
    fn of(mask: &Mask, line: u32) -> View {
        View {
            code: mask.code(line).chars().collect(),
            text: mask.outside_comments(line).chars().collect(),
        }
    }

    fn code(&self, span: Span) -> String {
        self.code[span.0..span.1].iter().collect()
    }

    fn written(&self, span: Span) -> String {
        let text: String = self.text[span.0..span.1].iter().collect();
        text.split_whitespace().collect::<Vec<&str>>().join(" ")
    }
}

/// What the assertion on a 1-based line is about, where it can be read: the
/// subjects, each bound to what the case gave its leading name at or above the
/// line, searching no higher than the line the case opens on.
#[must_use]
pub fn read(lang: Lang, mask: &Mask, line: u32, floor: u32) -> Option<Reading> {
    let here = |compared| Shape { line, compared };
    let shape = match lang {
        Lang::TypeScript | Lang::JavaScript => script(&View::of(mask, line)).map(here),
        Lang::Python => python(&View::of(mask, line)).map(here),
        Lang::Rust => rust(&View::of(mask, line)).map(here),
        Lang::Go => go(mask, line, floor),
        Lang::Bash | Lang::Other => None,
    }?;
    let hold = shape.compared.hold;
    let view = View::of(mask, shape.line);
    let (written, literal): (Vec<Span>, Vec<Span>) = shape
        .compared
        .spans
        .into_iter()
        .map(|span| trimmed(&view.code, span))
        .filter(|span| span.0 < span.1)
        .partition(|span| !is_literal(&view.code(*span)));
    // A string is blanked out of the code view, so a side that is one trims
    // to nothing and leaves no span behind; it is found among the line's
    // literals instead, as one no subject holds.
    let literals: Vec<String> = mask
        .literal_runs(shape.line)
        .into_iter()
        .filter(|run| {
            !written
                .iter()
                .any(|span| span.0 <= run.start && run.start < span.1)
        })
        .map(|run| run.text.trim_matches(['"', '\'', '`']).to_string())
        .collect();
    let subjects: Vec<Subject> = written
        .into_iter()
        .map(|span| bound(mask, &view, span, shape.line, floor))
        .collect();
    (!subjects.is_empty()).then_some(Reading {
        subjects,
        exact: matches!(hold, Hold::Whole | Hold::Absent),
        line: shape.line,
        against_literal: !literal.is_empty() || !literals.is_empty(),
        literals,
        against_absence: hold == Hold::Absent
            || (hold == Hold::Whole
                && literal
                    .iter()
                    .any(|span| ABSENCES.contains(&view.code(*span).as_str()))),
        values: literal.iter().map(|span| view.code(*span)).collect(),
        truth: match hold {
            Hold::Truth(span, turned) => Some(Truth {
                of: view.written(trimmed(&view.code, span)),
                turned,
            }),
            Hold::Whole | Hold::Absent | Hold::Part => None,
        },
    })
}

/// A subject as written, with what its leading name was last bound to, where
/// the case binds it.
fn bound(mask: &Mask, view: &View, span: Span, line: u32, floor: u32) -> Subject {
    let written = view.written(span);
    let root: String = view.code[span.0..span.1]
        .iter()
        .take_while(|character| is_identifier(**character))
        .collect();
    if root.is_empty() {
        return Subject {
            written,
            bound: None,
            binding: 0,
        };
    }
    let floor = floor.min(line);
    let found = (floor..=line).rev().find_map(|at| {
        let code = mask.code(at);
        let column = assigned_at(&code, &root)?;
        let bound = View::of(mask, at);
        let end = top_level(&bound.code, (column, bound.code.len()), &[";"])
            .map_or(bound.code.len(), |(at, _)| at);
        Some((at, continued(mask, &bound, (column, end), at, line)))
    });
    let binding = found.as_ref().map_or(0, |(at, _)| {
        (floor..=*at)
            .filter(|earlier| assigned_at(&mask.code(*earlier), &root).is_some())
            .count()
    });
    Subject {
        written,
        bound: found.map(|(_, text)| text),
        binding,
    }
}

/// What a name was bound to, read on past the line it starts on while a bracket
/// it opened is still open, up to the assertion's own line. Two bindings that
/// open the same way and go on to different values are two values: read by
/// their first line alone, every `[` or `join([` would bind the same thing.
fn continued(mask: &Mask, first: &View, span: Span, at: u32, line: u32) -> String {
    let depth = |code: &[char]| -> i32 {
        code.iter()
            .map(|character| opening(*character) - closing(*character))
            .sum()
    };
    let mut written = first.written(span);
    let mut open = depth(&first.code[span.0..span.1]);
    let mut next = at.saturating_add(1);
    while open > 0 && next < line {
        let more = View::of(mask, next);
        open += depth(&more.code);
        let piece = more.written((0, more.code.len()));
        if !piece.is_empty() {
            written.push(' ');
            written.push_str(&piece);
        }
        next = next.saturating_add(1);
    }
    written
}

/// The words of a matcher's name past the root that makes it an assertion.
fn checked(name: &str) -> Vec<String> {
    parts(name)
        .into_iter()
        .skip_while(|word| ROOTS.contains(&word.as_str()))
        .collect()
}

/// Whether a matcher's name compares two values whole.
fn pins_whole(name: &str) -> bool {
    let rest = checked(name);
    match rest.split_last() {
        Some((last, [])) if last == IDENTITY => true,
        Some((last, front)) => {
            EQUALS.contains(&last.as_str())
                && front.iter().all(|word| QUALIFIERS.contains(&word.as_str()))
        }
        None => false,
    }
}

/// What a matcher's name says by itself about the whole of its one subject: the
/// absence it has to be, or the recording it has to match.
fn names_the_value(name: &str) -> Option<Hold> {
    let rest = checked(name);
    if made_of(&rest, ABSENT) {
        return Some(Hold::Absent);
    }
    rest.iter()
        .any(|word| word == RECORDING)
        .then_some(Hold::Whole)
}

/// Whether a matcher asks only for the truth of its subject, and if it does,
/// whether the subject has to be false.
fn asks_a_truth(name: &str) -> Option<bool> {
    let rest = checked(name);
    if made_of(&rest, UNTRUTH) {
        return Some(true);
    }
    made_of(&rest, TRUTH).then_some(false)
}

/// Whether a matcher is one of these words, and the verb in front of it.
fn made_of(rest: &[String], words: &[&str]) -> bool {
    match rest {
        [word] => words.contains(&word.as_str()),
        [verb, word] => matches!(verb.as_str(), "be" | "is") && words.contains(&word.as_str()),
        _ => false,
    }
}

/// `expect(subject).matcher(expected)`, and the assertion libraries that hang
/// a matcher off one object: `assert.equal(actual, expected)`, `assert(ok)`.
fn script(view: &View) -> Option<Compared> {
    let code = &view.code;
    let spelled: String = code.iter().collect();
    let named = names(&spelled);
    let first = named.iter().find(|name| name.is_called())?;
    let open = paren_after(code, columns(code, first.end))?;
    let close = close_of(code, open)?;
    if first.text == "expect" {
        let subject = (open + 1, close);
        let chain = chain_after(code, close);
        let (matcher, front) = chain.split_last()?;
        let negated = front.iter().any(|(word, _)| word == NEGATION);
        if let Some(turned) = asks_a_truth(&matcher.0) {
            return Some(Compared::truth(subject, subject, turned != negated));
        }
        if negated {
            return Some(Compared::part(subject));
        }
        if let Some(hold) = names_the_value(&matcher.0) {
            return Some(Compared {
                spans: vec![subject],
                hold,
            });
        }
        if !pins_whole(&matcher.0) {
            return Some(Compared::part(subject));
        }
        let expected =
            paren_after(code, matcher.1).and_then(|open| arguments(code, open).into_iter().next());
        return Some(Compared::whole(
            std::iter::once(subject).chain(expected).collect(),
        ));
    }
    if first.segments.first() != Some(&"assert") {
        return None;
    }
    let args = arguments(code, open);
    if first.segments.len() > 1 {
        if let Some(whole) = whole(first.last(), &args) {
            return Some(whole);
        }
    }
    predicate(code, *args.first()?, Lang::TypeScript)
}

/// `assert subject == expected`, `assert member in subject`, and the methods
/// that begin with the same word.
fn python(view: &View) -> Option<Compared> {
    let code = &view.code;
    let start = code
        .iter()
        .position(|character| !character.is_whitespace())?;
    let keyword: String = code[start..]
        .iter()
        .take_while(|character| is_identifier(**character))
        .collect();
    if keyword == "assert" {
        let from = start + keyword.chars().count();
        let end = top_level(code, (from, code.len()), &[","]).map_or(code.len(), |(at, _)| at);
        return predicate(code, (from, end), Lang::Python);
    }
    let spelled: String = code.iter().collect();
    let named = names(&spelled);
    let name = named
        .iter()
        .find(|name| name.is_called() && name.last().starts_with("assert"))?;
    let open = paren_after(code, columns(code, name.end))?;
    let args = arguments(code, open);
    if let Some(whole) = whole(name.last(), &args) {
        return Some(whole);
    }
    if parts(name.last()).iter().any(|word| word == MEMBERSHIP) {
        return Some(Compared::part(*args.get(1)?));
    }
    predicate(code, *args.first()?, Lang::Python)
}

/// What a function named for a whole comparison compares: its first two
/// arguments, or the first alone where the name says what it has to be.
fn whole(name: &str, args: &[Span]) -> Option<Compared> {
    if let Some(hold) = names_the_value(name) {
        return Some(Compared {
            spans: vec![*args.first()?],
            hold,
        });
    }
    pins_whole(name).then(|| Compared::whole(args.iter().copied().take(2).collect()))
}

/// `assert_eq!(left, right)`, `assert_ne!(left, right)`, `assert!(predicate)`.
fn rust(view: &View) -> Option<Compared> {
    let code = &view.code;
    let spelled: String = code.iter().collect();
    let named = names(&spelled);
    let name = named
        .iter()
        .find(|name| name.is_macro() && name.last().contains("assert"))?;
    let bang = columns(code, name.end);
    let open = paren_after(code, bang + 1)?;
    let args = arguments(code, open);
    if let Some(whole) = whole(name.last(), &args) {
        return Some(whole);
    }
    if checked(name.last()).is_empty() {
        return predicate(code, *args.first()?, Lang::Rust);
    }
    Some(Compared::part(*args.first()?))
}

/// A Go test fails by telling its handle, under an `if` whose condition is the
/// failure: `got != want` asserts the two are equal. The assertion libraries
/// take the handle first and the values after it.
fn go(mask: &Mask, line: u32, floor: u32) -> Option<Shape> {
    let view = View::of(mask, line);
    let code = &view.code;
    let spelled: String = code.iter().collect();
    let named = names(&spelled);
    if let Some(name) = named
        .iter()
        .find(|name| name.is_called() && matches!(name.receiver(), Some("assert" | "require")))
    {
        let open = paren_after(code, columns(code, name.end))?;
        let args = arguments(code, open);
        let values: Vec<Span> = args.into_iter().skip(1).collect();
        let first = *values.first()?;
        let compared = match whole(name.last(), &values) {
            Some(whole) => whole,
            None => match asks_a_truth(name.last()) {
                Some(turned) => Compared::truth(first, first, turned),
                None => Compared::part(first),
            },
        };
        return Some(Shape { line, compared });
    }
    let header = (floor.min(line)..line).rev().find(|at| {
        let code = mask.code(*at);
        let opens_if = code
            .trim_start()
            .trim_start_matches('}')
            .trim_start()
            .trim_start_matches("else")
            .trim_start()
            .starts_with("if ");
        opens_if && block::block(Lang::Go, mask, *at, 0).is_some_and(|block| line <= block.last)
    })?;
    let view = View::of(mask, header);
    let code = &view.code;
    let keyword = code.iter().collect::<String>().find("if ")?;
    let from = columns(code, keyword) + 3;
    let brace = (from..code.len()).rev().find(|at| code[*at] == '{')?;
    let condition = match top_level(code, (from, brace), &[";"]) {
        Some((at, _)) => (at + 1, brace),
        None => (from, brace),
    };
    Some(Shape {
        line: header,
        compared: failure(code, condition)?,
    })
}

/// What a Go condition that fails a test asserts: the opposite of itself.
fn failure(code: &[char], span: Span) -> Option<Compared> {
    if top_level(code, span, &["&&", "||"]).is_some() {
        return None;
    }
    if let Some((at, operator)) = top_level(code, span, &["!=", "==", "<=", ">=", "<", ">"]) {
        let left = (span.0, at);
        let right = (at + operator.chars().count(), span.1);
        return Some(match operator {
            "!=" => Compared::whole(vec![left, right]),
            _ => Compared::part(left),
        });
    }
    let span = trimmed(code, span);
    let negated = code.get(span.0) == Some(&'!');
    let inner = if negated { (span.0 + 1, span.1) } else { span };
    let (callee, args) = call(code, inner)?;
    let name = code[callee.0..callee.1].iter().collect::<String>();
    let last = name.rsplit('.').next().unwrap_or(&name).to_string();
    if negated && pins_whole(&last) {
        return Some(Compared::whole(args.into_iter().take(2).collect()));
    }
    Some(Compared::part(*args.first()?))
}

/// What a predicate asserts about its subject: a comparison, a call on the
/// subject, a function handed the subject, or the subject itself.
fn predicate(code: &[char], span: Span, lang: Lang) -> Option<Compared> {
    // Python spells some operators as words with spaces around them, and a
    // literal before one is blanked to spaces, so the span is searched as it is
    // and each side trimmed afterwards.
    let joins: &[&str] = match lang {
        Lang::Python => &[" and ", " or "],
        _ => &["&&", "||"],
    };
    if top_level(code, span, joins).is_some() {
        return None;
    }
    let operators: &[&str] = match lang {
        Lang::Python => &[
            "==", "!=", "<=", ">=", "<", ">", " not in ", " in ", " is not ", " is ",
        ],
        _ => &["===", "!==", "==", "!=", "<=", ">=", "<", ">"],
    };
    if let Some((at, operator)) = top_level(code, span, operators) {
        let left = (span.0, at);
        let right = (at + operator.chars().count(), span.1);
        return Some(match operator {
            "===" | "==" if !near(code, right) && !near(code, left) => {
                Compared::whole(vec![left, right])
            }
            " is " => Compared::whole(vec![left, right]),
            " in " | " not in " => Compared::part(right),
            _ => Compared::part(left),
        });
    }
    let mut inner = trimmed(code, span);
    let mut turned = false;
    loop {
        inner = trimmed(code, inner);
        if code.get(inner.0) == Some(&'!') {
            inner.0 += 1;
        } else if code[inner.0..inner.1].starts_with(&['n', 'o', 't', ' ']) {
            inner.0 += 4;
        } else {
            break;
        }
        turned = !turned;
    }
    let subject = match call(code, inner) {
        Some((callee, args)) => match receiver(code, callee) {
            Some(subject) => subject,
            // A function handed only a literal is about its own answer.
            None => *args
                .iter()
                .find(|(from, to)| !is_literal(&code[*from..*to].iter().collect::<String>()))
                .unwrap_or(&inner),
        },
        None => inner,
    };
    Some(Compared::truth(subject, inner, turned))
}

/// Whether a side of a comparison is a nearness, `pytest.approx(…)`, which
/// compares within a slack rather than whole.
fn near(code: &[char], span: Span) -> bool {
    names(&code[span.0..span.1].iter().collect::<String>())
        .iter()
        .any(|name| {
            name.segments
                .iter()
                .any(|segment| slack(segment) == Some(Sense::Nearness))
        })
}

/// A call that is the whole of a span: the callee and the arguments.
fn call(code: &[char], span: Span) -> Option<(Span, Vec<Span>)> {
    if span.1 == 0 || code.get(span.1 - 1) != Some(&')') {
        return None;
    }
    let mut depth = 0_i32;
    let mut open = None;
    for at in (span.0..span.1).rev() {
        depth += closing(code[at]) - opening(code[at]);
        if depth == 0 {
            open = Some(at);
            break;
        }
    }
    let open = open?;
    let callee = trimmed(code, (span.0, open));
    if callee.0 >= callee.1 {
        return None;
    }
    Some((callee, arguments(code, open)))
}

/// The value a method is called on, where the callee is a member of one.
fn receiver(code: &[char], callee: Span) -> Option<Span> {
    let mut depth = 0_i32;
    for at in (callee.0..callee.1).rev() {
        depth += closing(code[at]) - opening(code[at]);
        if depth == 0 && code[at] == '.' {
            return Some((callee.0, at));
        }
    }
    None
}

/// The first place at the top of a span where one of the operators is written,
/// and which one, the longer spellings tried first at every place.
fn top_level<'a>(code: &[char], span: Span, operators: &[&'a str]) -> Option<(usize, &'a str)> {
    let mut depth = 0_i32;
    for at in span.0..span.1 {
        let character = code[at];
        if depth == 0 {
            for operator in operators {
                let length = operator.chars().count();
                if at + length > span.1 {
                    continue;
                }
                if !code[at..at + length].iter().copied().eq(operator.chars()) {
                    continue;
                }
                // An arrow, a shift, the end of a longer operator and the
                // brackets of a type handed to a call, `::<T>()`, join nothing.
                let before = at.checked_sub(1).map(|index| code[index]);
                let after = code.get(at + length).copied();
                let glued = matches!(after, Some('=' | '>' | '<'))
                    || matches!(before, Some('=' | '!' | '<' | '>' | '-' | ':'))
                    || (*operator == ">" && after == Some('('));
                if !glued || operator.starts_with(' ') {
                    return Some((at, operator));
                }
            }
        }
        depth += opening(character) - closing(character);
    }
    None
}

/// The arguments of the call whose parenthesis opens at a column, each as its
/// span.
fn arguments(code: &[char], open: usize) -> Vec<Span> {
    let Some(close) = close_of(code, open) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let mut depth = 0_i32;
    let mut start = open + 1;
    for (at, &character) in code.iter().enumerate().take(close).skip(open + 1) {
        if character == ',' && depth == 0 {
            found.push((start, at));
            start = at + 1;
        }
        depth += opening(character) - closing(character);
    }
    found.push((start, close));
    found
        .into_iter()
        .map(|span| trimmed(code, span))
        .filter(|span| span.0 < span.1)
        .collect()
}

/// The members a matcher chain reaches through after a call closes, each with
/// the column its name ends at.
fn chain_after(code: &[char], close: usize) -> Vec<(String, usize)> {
    let mut found = Vec::new();
    let mut at = close + 1;
    while code.get(at) == Some(&'.') {
        let word: String = code[at + 1..]
            .iter()
            .take_while(|character| is_identifier(**character))
            .collect();
        if word.is_empty() {
            break;
        }
        at += 1 + word.chars().count();
        found.push((word, at));
        if code.get(at) == Some(&'(') {
            match close_of(code, at) {
                Some(end) if code.get(end + 1) == Some(&'.') => at = end + 1,
                _ => break,
            }
        }
    }
    found
}

/// The column of the parenthesis a call opens at or after a column, passing
/// over spaces.
fn paren_after(code: &[char], from: usize) -> Option<usize> {
    let at = (from..code.len()).find(|at| !code[*at].is_whitespace())?;
    (code[at] == '(').then_some(at)
}

/// Where the bracket opening at a column closes on the same line.
fn close_of(code: &[char], open: usize) -> Option<usize> {
    let mut depth = 0_i32;
    for (at, character) in code.iter().enumerate().skip(open) {
        depth += opening(*character) - closing(*character);
        if depth == 0 {
            return Some(at);
        }
    }
    None
}

/// A span with the spaces at either end taken off.
fn trimmed(code: &[char], span: Span) -> Span {
    let mut span = span;
    while span.0 < span.1 && code[span.0].is_whitespace() {
        span.0 += 1;
    }
    while span.1 > span.0 && code[span.1 - 1].is_whitespace() {
        span.1 -= 1;
    }
    span
}

/// Whether a side is a literal: no name in it, once its strings are blanked,
/// or a value the language writes as a word.
fn is_literal(code: &str) -> bool {
    let code = code.trim();
    VALUE_WORDS.contains(&code)
        || !code
            .chars()
            .any(|character| character.is_alphabetic() || character == '_')
}

/// The column in characters that a byte offset of a line falls on.
fn columns(code: &[char], byte: usize) -> usize {
    let mut bytes = 0;
    for (at, character) in code.iter().enumerate() {
        if bytes >= byte {
            return at;
        }
        bytes += character.len_utf8();
    }
    code.len()
}

#[cfg(test)]
mod tests {
    use super::pins_whole;

    #[test]
    fn the_matchers_that_compare_whole_are_the_equalities_and_identity() {
        for name in [
            "toBe",
            "toEqual",
            "toStrictEqual",
            "assertEqual",
            "assertListEqual",
            "assert_eq",
            "debug_assert_eq",
            "Equal",
            "DeepEqual",
            "deepStrictEqual",
            "strictEqual",
            "equal",
        ] {
            assert!(pins_whole(name), "{name} compares whole");
        }
        for name in [
            "toContain",
            "toBeGreaterThan",
            "toMatch",
            "assertAlmostEqual",
            "assertCountEqual",
            "assertNotEqual",
            "assert_ne",
            "NotEqual",
            "Contains",
            "assert",
        ] {
            assert!(!pins_whole(name), "{name} does not compare whole");
        }
    }
}
