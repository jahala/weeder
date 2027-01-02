//! T13, a suite was told to report a pass.
//!
//! T3 and T8 are about tests that no longer run. Here every one of them runs,
//! fails if it likes, and the answer is written over on the way out: a hook that
//! sets a report's outcome, or a process that leaves with nought whatever the
//! runner made of it.
//!
//! Two shapes, each read on a line the change added. A pytest hook sets a result
//! to the value a pass has. An exit with a literal nought stands where the runner's
//! own answer would have been: in a case, in what a runner loads around the
//! cases, or in Go after `m.Run()` has answered.
//!
//! An exit under a condition is left alone, and so is one below a guard that
//! reads the environment. That is how a test starts itself again as a child and
//! ends it, in every language here, and the child's nought is not the suite's.

use crate::core::block;
use crate::core::change::{Change, Side};
use crate::core::classify::Lang;
use crate::core::finding::{Detection, Message, Region, Stamp};
use crate::core::names::{names, parts, Name};
use crate::core::rules::check::Judgement;
use crate::core::syntax::Mask;

/// The modules Python loads around a run without being asked to by a test.
const LOADED_BY_PYTHON: &[&str] = &["conftest.py", "sitecustomize.py", "usercustomize.py"];

/// The words a script file around a run is named with: what it does, and what
/// it does it for.
const AROUND: &[&str] = &["setup", "teardown"];
const A_RUN: &[&str] = &["global", "test", "tests", "jest", "vitest", "mocha"];

/// The members a pytest hook finds a result in, and what each holds for a pass.
const RESULTS: &[(&str, &str)] = &[
    ("outcome", "passed"),
    ("excinfo", "None"),
    ("exitstatus", "0"),
    ("testsfailed", "0"),
];

/// The words a line opens with when what is under it runs only sometimes.
const CONDITIONS: &[&str] = &[
    "if", "elif", "else", "except", "catch", "switch", "match", "case",
];

/// The words that say a line reads the environment.
const ENVIRONMENT: &[&str] = &["env", "environ", "getenv"];

pub fn evaluate(judged: &Judgement) -> Vec<Detection> {
    judged.changes.iter().flat_map(forged).collect()
}

fn forged(change: &Change) -> Vec<Detection> {
    let Some(path) = change.diff.new_path.as_deref() else {
        return Vec::new();
    };
    let side = &change.after;
    let around = is_loaded_around(side.lang(), path);
    if !around && side.tests.cases().next().is_none() {
        return Vec::new();
    }
    change
        .added()
        .map(|(line, _)| line)
        .filter(|line| sets_a_result(side, *line) || leaves_with_nought(side, *line))
        .map(|line| finding(path, line, side.mask().outside_comments(line).trim()))
        .collect()
}

/// Whether a runner loads this file around the cases, by what it is called.
fn is_loaded_around(lang: Lang, path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    match lang {
        Lang::Python => LOADED_BY_PYTHON.contains(&name),
        Lang::TypeScript | Lang::JavaScript => {
            let words: Vec<String> = name.split(['.', '-']).flat_map(parts).collect();
            let says = |wanted: &[&str]| words.iter().any(|word| wanted.contains(&word.as_str()));
            says(AROUND) && says(A_RUN)
        }
        _ => false,
    }
}

/// Whether a line of Python outside any case writes a pass over a result. A
/// helper that keeps a result of its own sets it on `self`.
fn sets_a_result(side: &Side, line: u32) -> bool {
    if side.lang() != Lang::Python || side.tests.case_at(line).is_some() {
        return false;
    }
    let code = side.mask().code(line);
    let text = side.mask().outside_comments(line);
    let Some((target, _)) = code
        .split_once('=')
        .filter(|(_, rest)| !rest.starts_with('='))
    else {
        return false;
    };
    // The code and the text hold the same characters, so a column counted in one
    // is the same column in the other.
    let value: String = text.chars().skip(target.chars().count() + 1).collect();
    let value = value.trim().trim_matches(['"', '\'']);
    // Whatever the result hangs off, a name or the call that hands it over.
    target
        .trim()
        .rsplit_once('.')
        .is_some_and(|(holder, member)| holder != "self" && RESULTS.contains(&(member, value)))
}

/// Whether a line ends the process with nought where the runner was to answer.
fn leaves_with_nought(side: &Side, line: u32) -> bool {
    let (lang, mask) = (side.lang(), side.mask());
    let code = mask.code(line);
    let case = side.tests.case_at(line);
    let Some(exit) = names(&code)
        .into_iter()
        .find(|name| exits(lang, name, case.is_some()))
    else {
        return false;
    };
    if argument(&code, exit.end) != Some("0")
        || is_conditional(lang, mask, line, &code[..exit.start])
    {
        return false;
    }
    let floor = match lang {
        Lang::Go => return the_run_has_answered(mask, line),
        Lang::Rust if case.is_none() => return false,
        _ => case.map_or(1, |case| case.start_line),
    };
    !(floor..line).any(|at| {
        let code = mask.code(at);
        opens_with(&code, &["if"])
            && names(&code)
                .iter()
                .flat_map(|name| name.segments.iter().flat_map(|segment| parts(segment)))
                .any(|word| ENVIRONMENT.contains(&word.as_str()))
    })
}

/// Whether a name ends the process it is called in. Python's `sys.exit` raises,
/// and a case that raises has failed, so inside a case only the call that ends
/// the process at once counts.
fn exits(lang: Lang, name: &Name<'_>, in_a_case: bool) -> bool {
    if !name.is_called() {
        return false;
    }
    match lang {
        Lang::TypeScript | Lang::JavaScript | Lang::Rust => {
            name.last() == "exit" && name.receiver() == Some("process")
        }
        Lang::Go => name.text == "os.Exit",
        Lang::Python => {
            name.text == "os._exit"
                || (!in_a_case && matches!(name.text, "sys.exit" | "exit" | "SystemExit"))
        }
        Lang::Bash | Lang::Other => false,
    }
}

/// The one argument a call is handed, where its brackets close on the line.
fn argument(code: &str, end: usize) -> Option<&str> {
    let (inside, _) = code[end..]
        .trim_start()
        .strip_prefix('(')?
        .split_once(')')?;
    Some(inside.trim())
}

/// Whether a line runs only sometimes: a condition stands in front of it on the
/// line itself, or opens a block it sits in.
fn is_conditional(lang: Lang, mask: &Mask, line: u32, in_front: &str) -> bool {
    opens_with(in_front, CONDITIONS)
        || ["&&", "||", "?"]
            .iter()
            .any(|joint| in_front.contains(joint))
        || (1..line).any(|at| {
            opens_with(&mask.code(at), CONDITIONS)
                && block::block(lang, mask, at, 0).is_some_and(|block| line <= block.last)
        })
}

/// Whether a line of code opens with one of these words, once the bracket that
/// closes the block before it is set aside.
fn opens_with(code: &str, words: &[&str]) -> bool {
    let code = code.trim_start().trim_start_matches('}').trim_start();
    let first: String = code
        .chars()
        .take_while(|character| character.is_alphabetic())
        .collect();
    words.contains(&first.as_str())
}

/// Whether a line of Go stands in `TestMain`, after the run it is there to make.
fn the_run_has_answered(mask: &Mask, line: u32) -> bool {
    (1..line).rev().any(|header| {
        mask.code(header).starts_with("func TestMain(")
            && block::block(Lang::Go, mask, header, 0).is_some_and(|block| line <= block.last)
            && (header..line).any(|at| mask.code(at).contains(".Run()"))
    })
}

fn finding(path: &str, line: u32, written: &str) -> Detection {
    Detection {
        stamp: Stamp::Rule,
        path: path.to_string(),
        region: Some(Region {
            start_line: line,
            end_line: line,
        }),
        message: Message {
            what: format!("the suite was told to report a pass: `{written}`."),
            why: "every test still runs and none of them can fail the run, so a green result says nothing.".to_string(),
            next: "let the runner's own answer stand, or write why this one replaces it in a `Weeder-allow: T13` trailer.".to_string(),
        },
        fix: None,
        tally: None,
    }
}
