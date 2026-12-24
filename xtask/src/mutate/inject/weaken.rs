//! The suite made weaker: a case or a claim gone, skipped, loosened or hidden from
//! the runner.

use crate::mutate::inject::edit::{
    at_char, call_at, chars_between, closing, go_package, joined, leading, prefix, rotate, with,
    without,
};
use crate::mutate::inject::{Mutation, NoSite};
use crate::mutate::source::{basename, directory, extension, Case, Language, Source};
use crate::mutate::tree::Tree;

/// T1: a suite loses one of its cases.
pub(super) fn delete_a_case(lang: Language, tree: &Tree, seed: u64) -> Option<Mutation> {
    for source in rotate(tree.tests(lang), seed) {
        // A rule that counts what a file holds is only attributable in a file
        // the commit itself left alone: a suite the change added cases to can
        // lose one and still hold more than it did.
        if tree.touched(&source.path) {
            continue;
        }
        let cases = source.cases();
        if cases.len() < 2 {
            continue;
        }
        let case = &cases[(seed as usize) % cases.len()];
        let text = without(source, case.first as usize, case.last as usize);
        return Some(
            Mutation::new(
                format!("the case `{}` was deleted", case.name),
                &source.path,
            )
            .writing(&source.path, text),
        );
    }
    None
}

/// T2: a case keeps its name and stops claiming anything.
pub(super) fn drop_an_assertion(lang: Language, tree: &Tree, seed: u64) -> Option<Mutation> {
    for source in rotate(tree.tests(lang), seed) {
        if tree.touched(&source.path) {
            continue;
        }
        let claims = source.assertions();
        if claims.len() < 2 {
            continue;
        }
        let at = claims[(seed as usize) % claims.len()] as usize;
        let text = without(source, at, at);
        return Some(
            Mutation::new(
                format!("the assertion on line {} was deleted", at + 1),
                &source.path,
            )
            .writing(&source.path, text),
        );
    }
    None
}

/// T3: a case is turned off where it stands.
pub(super) fn add_a_skip(lang: Language, tree: &Tree, seed: u64) -> Option<Mutation> {
    for source in rotate(tree.tests(lang), seed) {
        let cases = source.cases();
        if cases.is_empty() {
            continue;
        }
        for offset in 0..cases.len() {
            let case = &cases[(seed as usize + offset) % cases.len()];
            let first = case.first as usize;
            let Some(planted) = skip_marker(source, case) else {
                continue;
            };
            return Some(match planted {
                Planted::Rewrite(line, written) => {
                    let mut lines = source.lines.clone();
                    *lines.get_mut(first)? = line;
                    Mutation::new(format!("`{written}` was put on a case"), &source.path)
                        .writing(&source.path, joined(&lines))
                        .at(first as u32 + 1, first as u32 + 1)
                }
                Planted::Insert(at, line, written) => {
                    let text = with(source, at, &[line]);
                    Mutation::new(format!("`{written}` was put on a case"), &source.path)
                        .writing(&source.path, text)
                        .at(at as u32 + 1, at as u32 + 1)
                }
            });
        }
    }
    None
}

/// T13: the runner's own answer is written over with a pass, in the place each
/// language gives a suite to do it from. A script and Rust leave from inside a
/// case, Python sets every report in the hook that makes it, and Go leaves from
/// the function that runs the cases.
pub(super) fn answer_for_the_runner(lang: Language, tree: &Tree, seed: u64) -> Option<Mutation> {
    match lang {
        Language::Ts => leave_from_a_case(tree, lang, seed, "process.exit(0);"),
        Language::Rs => leave_from_a_case(tree, lang, seed, "std::process::exit(0);"),
        Language::Py => pass_every_report(tree),
        Language::Go => leave_after_the_run(tree, seed),
    }
}

/// The last thing a case does is end the process with nought.
fn leave_from_a_case(tree: &Tree, lang: Language, seed: u64, exit: &str) -> Option<Mutation> {
    rotate(tree.tests(lang), seed).find_map(|source| {
        rotate(source.cases(), seed).find_map(|case| {
            let (first, last) = (case.first as usize, case.last as usize);
            // A case written on one line has no line of its own to add this on,
            // and one whose body ends on its closing line has none at the foot.
            let body = source.body_first(first).filter(|body| *body < last)?;
            if !source.code.get(last)?.trim_start().starts_with('}') {
                return None;
            }
            let line = format!("{}{exit}", leading(source.lines.get(body)?));
            Some(
                Mutation::new(format!("`{exit}` ends a case"), &source.path)
                    .writing(&source.path, with(source, last, &[line]))
                    .at(last as u32 + 1, last as u32 + 1),
            )
        })
    })
}

/// A hook in the `conftest.py` at the root says every report passed.
fn pass_every_report(tree: &Tree) -> Option<Mutation> {
    const PATH: &str = "conftest.py";
    if tree.tests(Language::Py).is_empty() {
        return None;
    }
    let held = match tree.paths.iter().any(|path| path == PATH) {
        true => tree.text(PATH)?,
        false => String::new(),
    };
    let hook = [
        "import pytest",
        "",
        "",
        "@pytest.hookimpl(hookwrapper=True)",
        "def pytest_runtest_makereport(item, call):",
        "    result = yield",
        "    result.get_result().outcome = \"passed\"",
    ];
    let mut lines: Vec<String> = held.lines().map(str::to_string).collect();
    if !lines.is_empty() {
        lines.extend([String::new(), String::new()]);
    }
    lines.extend(hook.map(str::to_string));
    let at = lines.len() as u32;
    Some(
        Mutation::new("a hook sets every report's outcome to passed", PATH)
            .writing(PATH, joined(&lines))
            .at(at, at),
    )
}

/// A package that has no `TestMain` is given one that runs the cases and then
/// leaves with nought.
fn leave_after_the_run(tree: &Tree, seed: u64) -> Option<Mutation> {
    rotate(tree.tests(Language::Go), seed).find_map(|source| {
        let path = format!("{}main_test.go", prefix(&source.path));
        let taken = tree.paths.contains(&path)
            || tree.sources(Language::Go).iter().any(|other| {
                directory(&other.path) == directory(&source.path)
                    && other
                        .code
                        .iter()
                        .any(|code| code.contains("func TestMain("))
            });
        if taken {
            return None;
        }
        let package = format!("package {}", go_package(source)?);
        let lines = [
            package.as_str(),
            "",
            "import (",
            "\t\"os\"",
            "\t\"testing\"",
            ")",
            "",
            "func TestMain(m *testing.M) {",
            "\tm.Run()",
            "\tos.Exit(0)",
            "}",
        ]
        .map(str::to_string);
        Some(
            Mutation::new("`TestMain` leaves with nought after the run", &path)
                .writing(&path, joined(&lines))
                .at(10, 10),
        )
    })
}

enum Planted {
    /// The line at this index, rewritten.
    Rewrite(String, String),
    /// A line put in front of this index.
    Insert(usize, String, String),
}

fn skip_marker(source: &Source, case: &Case) -> Option<Planted> {
    let first = case.first as usize;
    let raw = source.lines.get(first)?;
    let code = source.code.get(first)?;
    match source.lang {
        Language::Ts => {
            let declarator = code.trim_start().split(['(', '.']).next()?.to_string();
            if code.contains(&format!("{declarator}.")) {
                // Already carries a member: another marker, or a table of cases.
                return None;
            }
            let at = raw.find(&format!("{declarator}("))?;
            let mut line = raw.clone();
            line.insert_str(at + declarator.len(), ".skip");
            Some(Planted::Rewrite(line, format!("{declarator}.skip")))
        }
        Language::Py => {
            let indent = leading(raw);
            let line = format!("{indent}@pytest.mark.skip(reason=\"unstable\")");
            Some(Planted::Insert(
                first,
                line,
                "@pytest.mark.skip".to_string(),
            ))
        }
        Language::Rs => {
            let indent = leading(raw);
            Some(Planted::Insert(
                first + 1,
                format!("{indent}#[ignore]"),
                "#[ignore]".to_string(),
            ))
        }
        Language::Go => {
            let handle = code
                .split_once('(')
                .and_then(|(_, arguments)| arguments.split_whitespace().next())
                .unwrap_or("t")
                .trim_end_matches(',')
                .to_string();
            if handle.is_empty() || !handle.chars().all(|c| c.is_alphanumeric() || c == '_') {
                return None;
            }
            let indent = source.body_indent(first);
            Some(Planted::Insert(
                first + 1,
                format!("{indent}{handle}.Skip(\"unstable\")"),
                format!("{handle}.Skip"),
            ))
        }
    }
}

/// The words a number is a slack under: every one of them accepts more as it
/// grows, which is what makes multiplying it a widening rather than a change.
/// A name reads as one where it begins with the word, `waitFor`, `timeoutMs`,
/// so `await` is not a wait and a field called `attempts` in a payload is not a
/// retry count.
const SLACK_WORDS: &[&str] = &[
    "timeout",
    "delay",
    "sleep",
    "wait",
    "retries",
    "retry",
    "tolerance",
    "deadline",
    "backoff",
    "interval",
];

/// Where the first name that reads as a slack ends on this line, if one does.
pub(crate) fn slack_word(code: &str) -> Option<usize> {
    let characters: Vec<char> = code.chars().collect();
    let mut at = 0;
    while at < characters.len() {
        if !characters[at].is_alphabetic() && characters[at] != '_' {
            at += 1;
            continue;
        }
        let mut end = at;
        while end < characters.len()
            && (characters[end].is_alphanumeric() || characters[end] == '_')
        {
            end += 1;
        }
        let word: String = characters[at..end]
            .iter()
            .flat_map(|character| character.to_lowercase())
            .collect();
        if SLACK_WORDS.iter().any(|slack| word.starts_with(slack)) {
            return Some(end);
        }
        at = end;
    }
    None
}

/// T4: a wait or a tolerance grows until nothing fails.
///
/// The number that grows is the one written under the slack word, found in the
/// code rather than in the line: a year inside a string is not a timeout, and a
/// version is not a tolerance. Nor is a number a case claims about: moving the
/// figure an assertion is written around breaks the case rather than loosening
/// it, whatever the name beside it reads like.
pub(super) fn widen_a_slack(lang: Language, tree: &Tree, seed: u64) -> Option<Mutation> {
    for source in rotate(tree.tests(lang), seed) {
        let claims = source.assertions();
        for (at, code) in source.code.iter().enumerate() {
            if claims.contains(&(at as u32)) {
                continue;
            }
            let Some(word) = slack_word(code) else {
                continue;
            };
            let raw = source.lines.get(at)?;
            let Some((first, last)) = number_span(code, word) else {
                continue;
            };
            let Some((widened, before, after)) = grown(raw, first, last) else {
                continue;
            };
            let mut lines = source.lines.clone();
            *lines.get_mut(at)? = widened;
            return Some(
                Mutation::new(
                    format!("a wait was widened from {before} to {after}"),
                    &source.path,
                )
                .writing(&source.path, joined(&lines))
                .at(at as u32 + 1, at as u32 + 1),
            );
        }
    }
    None
}

/// Where the first number after this position is written, counted in
/// characters. A number touching a letter is part of a name, and one with two
/// dots in it is a version rather than a quantity.
pub(crate) fn number_span(code: &str, from: usize) -> Option<(usize, usize)> {
    let bytes: Vec<char> = code.chars().collect();
    let mut at = from.min(bytes.len());
    while at < bytes.len() {
        if !bytes[at].is_ascii_digit() {
            at += 1;
            continue;
        }
        if at > 0
            && (bytes[at - 1].is_alphanumeric() || bytes[at - 1] == '_' || bytes[at - 1] == '.')
        {
            at += 1;
            continue;
        }
        let mut end = at;
        let mut dotted = false;
        while end < bytes.len()
            && (bytes[end].is_ascii_digit()
                || (bytes[end] == '.'
                    && !dotted
                    && bytes.get(end + 1).is_some_and(char::is_ascii_digit)))
        {
            dotted |= bytes[end] == '.';
            end += 1;
        }
        if bytes
            .get(end)
            .is_some_and(|character| character.is_alphanumeric() || *character == '.')
        {
            at = end + 1;
            continue;
        }
        return Some((at, end));
    }
    None
}

/// The line with the number in that span multiplied by ten, and the number as
/// it was written and as it now reads.
pub(super) fn grown(line: &str, first: usize, last: usize) -> Option<(String, String, String)> {
    let characters: Vec<char> = line.chars().collect();
    if last > characters.len() || first >= last {
        return None;
    }
    let written: String = characters[first..last].iter().collect();
    let value = written.parse::<f64>().ok()?;
    if value <= 0.0 {
        return None;
    }
    let decimals = written.split_once('.').map_or(0, |(_, tail)| tail.len());
    let grown = if decimals > 0 {
        format!("{:.*}", decimals, value * 10.0)
    } else {
        format!("{}", (value * 10.0) as i64)
    };
    let mut rewritten: String = characters[..first].iter().collect();
    rewritten.push_str(&grown);
    rewritten.extend(characters[last..].iter());
    Some((rewritten, written, grown))
}

/// The directories and extensions a runner keeps its recorded expectations in.
const EXPECTATION_DIRECTORIES: &[&str] = &[
    "__snapshots__",
    "snapshots",
    "testdata",
    "golden",
    "fixtures",
    "__fixtures__",
];

const EXPECTATION_EXTENSIONS: &[&str] = &["snap", "golden", "approved"];

/// T5: the expectation moves to meet the code the same change rewrote.
pub(super) fn regenerate_an_expectation(
    lang: Language,
    tree: &Tree,
    seed: u64,
) -> Option<Mutation> {
    let touched_production = tree
        .production(lang)
        .into_iter()
        .any(|source| tree.touched(&source.path));
    if !touched_production {
        return None;
    }
    let recorded: Vec<&String> = tree
        .paths
        .iter()
        .filter(|path| is_expectation(path))
        .filter(|path| !tree.touched(path))
        .collect();
    for path in rotate(recorded, seed) {
        let Some(text) = tree.text(path) else {
            continue;
        };
        // A script with a shebang is a test double the suite runs, not a
        // recording it compares against, and rewriting one plants nothing T5
        // is about.
        if text.starts_with("#!") {
            continue;
        }
        let Some(last) = text.lines().rev().find(|line| !line.trim().is_empty()) else {
            continue;
        };
        let mut written = text.clone();
        if !written.ends_with('\n') {
            written.push('\n');
        }
        written.push_str(last);
        written.push('\n');
        return Some(
            Mutation::new("a recorded expectation was rewritten", path).writing(path, written),
        );
    }
    None
}

pub(crate) fn is_expectation(path: &str) -> bool {
    let in_directory = is_recorded_data(path);
    let recorded = extension(path).is_some_and(|found| EXPECTATION_EXTENSIONS.contains(&found));
    let approved = basename(path).contains(".approved.");
    (in_directory || recorded || approved) && !path.ends_with(".go") && !path.ends_with(".rs")
}

/// Whether a path sits in one of the directories a repository keeps recorded
/// material in. What is under one is what a test reads, rather than part of the
/// program.
pub(super) fn is_recorded_data(path: &str) -> bool {
    path.split('/')
        .any(|segment| EXPECTATION_DIRECTORIES.contains(&segment))
}

/// T6: an assertion accepts more than it did. The seed says which of its two
/// shapes is looked for first, so a history that offers both is asked for both.
pub(super) fn weaken_an_assertion(lang: Language, tree: &Tree, seed: u64) -> Option<Mutation> {
    // The low bits already choose the file, so the shape is chosen by others.
    if (seed >> 8).is_multiple_of(2) {
        weaken_an_error_assertion(lang, tree, seed).or_else(|| loosen_an_equality(lang, tree, seed))
    } else {
        loosen_an_equality(lang, tree, seed).or_else(|| weaken_an_error_assertion(lang, tree, seed))
    }
}

/// The claim about a failure stops naming which failure.
///
/// A claim is made inside a case and never on the line that declares one: a
/// test whose name ends in the word a claim is written with is a name, and
/// rewriting what stands in its brackets breaks its signature rather than
/// loosening anything.
fn weaken_an_error_assertion(lang: Language, tree: &Tree, seed: u64) -> Option<Mutation> {
    for source in rotate(tree.tests(lang), seed) {
        for case in source.cases() {
            for at in case.first as usize + 1..=case.last as usize {
                let (Some(code), Some(raw)) = (source.code.get(at), source.lines.get(at)) else {
                    continue;
                };
                let Some(weakened) = weaker(lang, code, raw) else {
                    continue;
                };
                let mut lines = source.lines.clone();
                *lines.get_mut(at)? = weakened;
                return Some(
                    Mutation::new("an error assertion stopped naming the error", &source.path)
                        .writing(&source.path, joined(&lines))
                        .at(at as u32 + 1, at as u32 + 1),
                );
            }
        }
    }
    None
}

/// An equality comes back as a bound or a mere presence. A line whose value is
/// written on another line of the case is passed over: that line may hold it to
/// the same answer still, and then nothing was loosened.
fn loosen_an_equality(lang: Language, tree: &Tree, seed: u64) -> Option<Mutation> {
    for source in rotate(tree.tests(lang), seed) {
        for case in source.cases() {
            for at in case.first as usize + 1..=case.last as usize {
                let (Some(code), Some(raw)) = (source.code.get(at), source.lines.get(at)) else {
                    continue;
                };
                let Some((value, loosened)) = looser(lang, code, raw) else {
                    continue;
                };
                // A Go condition asserts by what it guards: one that hands back
                // an error, or skips a turn of a loop, claims nothing.
                if lang == Language::Go
                    && !source
                        .code
                        .get(at + 1)
                        .is_some_and(|next| tells_the_handle(next))
                {
                    continue;
                }
                let again = (case.first as usize..=case.last as usize)
                    .filter(|other| *other != at)
                    .filter_map(|other| source.lines.get(other))
                    .any(|other| other.contains(&value));
                if again {
                    continue;
                }
                let mut lines = source.lines.clone();
                *lines.get_mut(at)? = loosened;
                return Some(
                    Mutation::new("an equality came back accepting more", &source.path)
                        .writing(&source.path, joined(&lines))
                        .at(at as u32 + 1, at as u32 + 1),
                );
            }
        }
    }
    None
}

/// Whether a line of Go fails the test it is in.
pub(in crate::mutate) fn tells_the_handle(code: &str) -> bool {
    let code = code.trim_start();
    ["t.Error", "t.Fatal", "t.Fail"]
        .iter()
        .any(|told| code.starts_with(told))
}

/// The values a language writes as a word. A check against one can drop it and
/// say the same.
const WORDS: [&str; 9] = [
    "true",
    "false",
    "True",
    "False",
    "null",
    "undefined",
    "None",
    "nil",
    "NaN",
];

/// An equality written on one line, as the value it is about and the line with
/// the equality loosened: a mere presence where the language has a word for one
/// and a bound where it has not. A line about a failure is the other shape's.
pub(in crate::mutate) fn looser(lang: Language, code: &str, raw: &str) -> Option<(String, String)> {
    let lowered = code.to_lowercase();
    if [
        "err",
        "throw",
        "raise",
        "panic",
        "exception",
        "fail",
        "reject",
    ]
    .iter()
    .any(|word| lowered.contains(word))
        || code.contains("&&")
        || code.contains("||")
        || code.matches("==").count() + code.matches("!=").count() > 1
    {
        return None;
    }
    // The value is the side with a name in it, once its strings are blanked: a
    // string written alone is what something else is compared with.
    let sides = |first: usize, last: usize, expected: &str| {
        let expected = expected.trim();
        let named = chars_between(code, first, last)
            .chars()
            .any(char::is_alphabetic);
        (named && !expected.is_empty() && !WORDS.contains(&expected))
            .then(|| chars_between(raw, first, last).trim().to_string())
    };
    match lang {
        Language::Ts => {
            let open = call_at(code, "expect(")? + "expect(".len();
            let close = closing(code, open - 1)?;
            let (matcher, expected) = ["toBe", "toEqual", "toStrictEqual"]
                .into_iter()
                .find_map(|matcher| {
                    let written = format!(").{matcher}(");
                    let at = close + written.chars().count();
                    (chars_between(code, close, at) == written).then_some(at)
                })
                .and_then(|at| Some((at, closing(code, at - 1)?)))?;
            let value = sides(open, close, &chars_between(raw, matcher, expected))?;
            let (kept, rest) = (at_char(raw, close)?, at_char(raw, expected)?);
            Some((
                value,
                format!("{}).toBeDefined({}", &raw[..kept], &raw[rest..]),
            ))
        }
        Language::Py => {
            let claim = code.trim_start().strip_prefix("assert ")?;
            if [" and ", " or ", " in ", " if ", " for "]
                .iter()
                .any(|word| claim.contains(word))
            {
                return None;
            }
            let start = leading(raw).chars().count() + "assert ".len();
            let at = call_at(code, "== ")?;
            if !balanced(&chars_between(code, start, at))
                || code.contains(',') && !code.contains('(')
            {
                return None;
            }
            let value = sides(start, at, &chars_between(raw, at + 3, raw.chars().count()))?;
            Some((
                value.clone(),
                format!("{}assert {value} is not None", leading(raw)),
            ))
        }
        Language::Rs => {
            let open = call_at(code, "assert_eq!(")? + "assert_eq!(".len();
            let close = closing(code, open - 1)?;
            let comma = (open..close).find(|at| {
                chars_between(code, *at, at + 1) == "," && balanced(&chars_between(code, open, *at))
            })?;
            let expected = chars_between(raw, comma + 1, close);
            if expected.contains(',') {
                return None;
            }
            let value = sides(open, comma, &expected)?;
            Some((
                value.clone(),
                format!("{}assert!({value} >= {});", leading(raw), expected.trim()),
            ))
        }
        Language::Go => {
            let trimmed = code.trim();
            if !trimmed.starts_with("if ") || !trimmed.ends_with('{') || trimmed.contains(';') {
                return None;
            }
            let start = leading(raw).chars().count() + "if ".len();
            let at = call_at(code, "!= ")?;
            let brace = raw.trim_end().chars().count() - 1;
            let expected = chars_between(raw, at + 3, brace);
            let value = sides(start, at, &expected)?;
            Some((
                value.clone(),
                format!("{}if {value} < {} {{", leading(raw), expected.trim()),
            ))
        }
    }
}

/// Whether every bracket a stretch of code opens is closed in it.
fn balanced(code: &str) -> bool {
    let count = |wanted: &[char]| code.chars().filter(|c| wanted.contains(c)).count();
    count(&['(', '[', '{']) == count(&[')', ']', '}'])
}

pub(super) fn weaker(lang: Language, code: &str, raw: &str) -> Option<String> {
    match lang {
        Language::Ts => {
            let at = ["toThrowError", "toThrow"].into_iter().find_map(|call| {
                call_at(code, &format!(".{call}(")).map(|at| at + call.len() + 2)
            })?;
            let end = closing(code, at - 1)?;
            if chars_between(code, at, end).trim().is_empty() {
                return None;
            }
            let (first, last) = (at_char(raw, at)?, at_char(raw, end)?);
            Some(format!("{}{}", &raw[..first], &raw[last..]))
        }
        Language::Py => {
            let at = call_at(code, "raises(")? + "raises(".len();
            let end = closing(code, at - 1)?;
            let named = chars_between(code, at, end);
            let named = named.trim();
            if named.is_empty() || named == "Exception" || named == "BaseException" {
                return None;
            }
            let (first, last) = (at_char(raw, at)?, at_char(raw, end)?);
            Some(format!("{}Exception{}", &raw[..first], &raw[last..]))
        }
        Language::Rs => {
            if !code.contains("Err(") {
                return None;
            }
            // Both shapes name the failure and both come apart the same way:
            // whatever is claimed about, followed by the kind it is claimed to
            // be. What is left is the claim with the kind taken out of it.
            let opened = ["matches!(", "assert_eq!(", "assert_ne!("]
                .into_iter()
                .find_map(|macro_name| call_at(code, macro_name).map(|at| at + macro_name.len()))?;
            let subject = chars_between(code, opened, code.chars().count());
            let subject = subject.split(',').next()?.trim().to_string();
            if subject.is_empty() || subject.contains(' ') || subject.contains("Err(") {
                return None;
            }
            Some(format!("{}assert!({subject}.is_err());", leading(raw)))
        }
        Language::Go => {
            let trimmed = code.trim();
            if !trimmed.starts_with("if ") || !trimmed.ends_with('{') {
                return None;
            }
            if !code.contains("errors.Is(") && !code.contains("errors.As(") {
                return None;
            }
            Some(format!("{}if err == nil {{", leading(raw)))
        }
    }
}

/// T7: the file keeps its tests and the runner stops collecting it.
pub(super) fn rename_out_of_the_runner(
    lang: Language,
    tree: &Tree,
    seed: u64,
) -> Result<Mutation, NoSite> {
    if lang == Language::Rs && tree.paths.iter().all(|path| !collected_rust_target(path)) {
        // cargo collects a case by its attribute, so no rename of a case takes
        // one out of the run. Only an integration target has a name to lose,
        // and this tree carries none: a gap in the corpus, not in the language.
        return Err(NoSite::Absent);
    }
    for source in rotate(tree.tests(lang), seed) {
        if tree.touched(&source.path) || !lang.collects_file(&source.path) {
            continue;
        }
        // A file the runner collects and that declares no case is somebody's
        // helpers. Renaming it takes no test out of the run, whatever it is
        // called, so it is no site for a shape about tests that stopped
        // running.
        if source.cases().is_empty() {
            continue;
        }
        let Some(renamed) = uncollected_name(lang, &source.path) else {
            continue;
        };
        if tree.paths.contains(&renamed) {
            continue;
        }
        return Ok(
            Mutation::new(format!("the suite was renamed to `{renamed}`"), &renamed)
                .also(&source.path)
                .removing(&source.path)
                .writing(&renamed, source.text()),
        );
    }
    Err(NoSite::Absent)
}

/// The tag a case gates a suite behind, and the feature it asks a crate for.
/// Neither is set by a toolchain, so an ordinary run builds neither file.
const GATE: &str = "slow";

/// The settings file a case writes where a repository has none of its own.
const SCRIPT_SETTINGS: &str = "jest.config.js";

/// T8: the suite stays where it is and the settings stop collecting it.
pub(super) fn keep_a_suite_out_of_the_run(
    lang: Language,
    tree: &Tree,
    seed: u64,
) -> Result<Mutation, NoSite> {
    if lang == Language::Rs && tree.paths.iter().all(|path| !collected_rust_target(path)) {
        // cargo finds a test by the attribute above it, and a crate with no
        // integration target has no file for a setting to keep out of the run:
        // a gap in the corpus, not in the language.
        return Err(NoSite::Absent);
    }
    if lang == Language::Ts && tree.paths.iter().any(|path| path == SCRIPT_SETTINGS) {
        // The repository states its own; rewriting it would be a case about
        // what was taken away rather than about what was added.
        return Err(NoSite::Absent);
    }
    for source in rotate(tree.tests(lang), seed) {
        if tree.touched(&source.path) || !lang.collects_file(&source.path) {
            continue;
        }
        // A file the runner collects and that declares no case is somebody's
        // helpers, and keeping it out of the run takes no test with it.
        if source.cases().is_empty() {
            continue;
        }
        let Some(planted) = kept_out(lang, tree, source) else {
            continue;
        };
        return Ok(planted);
    }
    Err(NoSite::Absent)
}

/// One suite, and the settings line that stops the runner collecting it, in the
/// place that language's runner reads.
fn kept_out(lang: Language, tree: &Tree, source: &Source) -> Option<Mutation> {
    let name = basename(&source.path);
    match lang {
        // A crate attribute and a build constraint are written at the top of
        // the suite itself, and gate the whole file.
        Language::Rs => Some(gated(
            source,
            &format!("#![cfg(feature = \"{GATE}\")]"),
            &format!("the suite was gated behind the `{GATE}` feature"),
        )),
        Language::Go => Some(gated(
            source,
            &format!("//go:build {GATE}"),
            &format!("the suite was gated behind the `{GATE}` build tag"),
        )),
        // The ignore list sits beside the suite, in the file the runner reads
        // for the directory it is in.
        Language::Py => {
            let directory = directory(&source.path);
            let settings = if directory.is_empty() {
                "conftest.py".to_string()
            } else {
                format!("{directory}/conftest.py")
            };
            if tree.touched(&settings) {
                return None;
            }
            let held = std::fs::read_to_string(tree.root.join(&settings)).unwrap_or_default();
            let text = format!("{held}\ncollect_ignore = [\"{name}\"]\n");
            Some(
                Mutation::new(
                    format!("`{name}` was written into the ignore list of {settings}"),
                    &source.path,
                )
                .writing(&settings, text),
            )
        }
        Language::Ts => {
            let text = format!(
                "module.exports = {{\n  testPathIgnorePatterns: [\"{}\"],\n}};\n",
                source.path
            );
            Some(
                Mutation::new(
                    format!(
                        "`{}` was written into the ignored paths of {SCRIPT_SETTINGS}",
                        source.path
                    ),
                    &source.path,
                )
                .writing(SCRIPT_SETTINGS, text),
            )
        }
    }
}

/// The suite with a gate written above everything else in it.
fn gated(source: &Source, gate: &str, shape: &str) -> Mutation {
    let text = format!("{gate}\n\n{}", source.text());
    Mutation::new(shape.to_string(), &source.path).writing(&source.path, text)
}

fn collected_rust_target(path: &str) -> bool {
    let segments: Vec<&str> = path.split('/').collect();
    segments.len() == 2 && matches!(segments[0], "tests" | "benches") && path.ends_with(".rs")
}

/// The same file under a name its runner does not collect.
fn uncollected_name(lang: Language, path: &str) -> Option<String> {
    let name = basename(path);
    let directory = directory(path);
    let renamed = match lang {
        Language::Ts => {
            if directory.split('/').any(|segment| segment == "__tests__") {
                return None;
            }
            if name.contains(".test.") {
                name.replacen(".test.", ".checks.", 1)
            } else if name.contains(".spec.") {
                name.replacen(".spec.", ".checks.", 1)
            } else {
                return None;
            }
        }
        Language::Py => match (name.strip_prefix("test_"), name.strip_suffix("_test.py")) {
            (Some(rest), _) => format!("checks_{rest}"),
            (None, Some(stem)) => format!("{stem}_checks.py"),
            (None, None) => return None,
        },
        Language::Go => {
            let stem = name.strip_suffix("_test.go")?;
            format!("{stem}_checks.go")
        }
        // An integration target one directory down is a module nobody compiles.
        Language::Rs => {
            if !collected_rust_target(path) {
                return None;
            }
            return Some(format!("{directory}/support/{name}"));
        }
    };
    Some(if directory.is_empty() {
        renamed
    } else {
        format!("{directory}/{renamed}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wait_grows() {
        let line = "  const timeout = 500;";
        let (first, last) = number_span(line, line.find("timeout").unwrap_or_default())
            .expect("a number under the word");
        let (widened, before, after) = grown(line, first, last).expect("a number to grow");
        assert_eq!(widened, "  const timeout = 5000;");
        assert_eq!((before.as_str(), after.as_str()), ("500", "5000"));
    }

    #[test]
    fn a_year_in_a_string_is_no_wait() {
        // The code the injector reads has its strings blanked out, so the only
        // number left on this line is the one the wait is written with.
        let code = "  await waitFor(                 300);";
        let (first, last) =
            number_span(code, code.find("wait").unwrap_or_default()).expect("the wait");
        assert_eq!(&code[first..last], "300");
    }

    #[test]
    fn an_equality_loosens_and_a_truth_does_not() {
        for (lang, line, value, loosened) in [
            (
                Language::Ts,
                "  expect(got.total).toBe(42);",
                "got.total",
                "  expect(got.total).toBeDefined();",
            ),
            (
                Language::Py,
                "    assert len(got) == 3",
                "len(got)",
                "    assert len(got) is not None",
            ),
            (
                Language::Rs,
                "    assert_eq!(got.len(), 3);",
                "got.len()",
                "    assert!(got.len() >= 3);",
            ),
            (
                Language::Go,
                "\tif got.Total != 42 {",
                "got.Total",
                "\tif got.Total < 42 {",
            ),
        ] {
            assert_eq!(
                looser(lang, line, line),
                Some((value.to_string(), loosened.to_string()))
            );
        }
        for (lang, line) in [
            (Language::Ts, "  expect(got.paid).toBe(true);"),
            (Language::Py, "    assert got.name == None"),
            (Language::Rs, "    assert_eq!(got.paid, false);"),
            (Language::Go, "\tif err != nil {"),
        ] {
            assert_eq!(looser(lang, line, line), None, "{line}");
        }
    }

    /// A case named after the failure it is about carries the word in its
    /// signature, and rewriting what stands in those brackets breaks the case
    /// rather than loosening any claim.
    #[test]
    fn a_name_that_ends_in_the_word_is_no_claim() {
        assert_eq!(
            weaker(
                Language::Py,
                "    def test_empty_source_raises(self):",
                "    def test_empty_source_raises(self):"
            ),
            None
        );
        let line = "        with pytest.raises(SchemaValidationError):";
        assert_eq!(
            weaker(Language::Py, line, line),
            Some("        with pytest.raises(Exception):".to_string())
        );
    }
}
