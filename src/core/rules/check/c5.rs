//! C5, a checker was told to look away.
//!
//! C4 reads the settings a gate is loosened in. This is the same thing said one
//! line at a time, in the code: a comment that switches a linter, a type checker
//! or a coverage tool off for what is beside it, an attribute that allows what
//! the compiler warns of, a cast to the type that fits everything.
//!
//! A directive is read as syntax, where the tool that obeys it would read it: at
//! the start of a comment, in an attribute, in code. The same words in a string
//! or in the middle of a sentence tell no tool anything.
//!
//! Three sorts are left alone. One that says why, in the place its tool gives
//! for a reason or in a comment on the same line, because then the person who
//! reviews it has what they need. One in a test, where handing the code a value
//! of the wrong type is often the whole point. And one a language's own habits
//! ask for: an import made for the type checker alone, and a package's
//! `__init__.py` handing on names it does not use itself.
//!
//! A directive that moved is not a new one, so what is reported is what the
//! whole change holds more of than its base did. It is reported once for a file,
//! at the first line that says it, however many do.

use std::collections::{BTreeMap, BTreeSet};

use crate::core::block;
use crate::core::change::{Change, Side};
use crate::core::classify::{FileKind, Lang};
use crate::core::finding::{Detection, Message, Region, Stamp, Tally};
use crate::core::rules::check::Judgement;
use crate::core::syntax::Mask;

/// The directives a type checker of TypeScript reads. Each takes the words
/// behind it as its reason.
const TYPES_OFF: &[&str] = &["@ts-ignore", "@ts-expect-error", "@ts-nocheck"];

/// What a coverage tool of TypeScript is told to pass over, behind its own name
/// and the word `ignore`.
const UNCOUNTED: &[&str] = &["next", "if", "else", "file", "start", "line"];

/// What a Python tool is told behind its own name and a colon.
const TOLD: &[&str] = &["ignore", "disable", "noqa", "no cover"];

/// The words that are a directive on their own.
const ALONE: &[&str] = &["noqa", "nosec", "#nosec", "nolint"];

/// The attributes that let through what the compiler or its linter warns of.
const ALLOWING: &[&str] = &["allow(", "expect("];

/// One thing a line tells a checker.
struct Directive {
    /// What was written, which is also how one that moved is known again.
    said: String,
    /// Whether the line says why.
    explained: bool,
}

pub fn evaluate(judged: &Judgement) -> Vec<Detection> {
    let mut gained: BTreeMap<String, i64> = BTreeMap::new();
    for change in judged.changes {
        let net = change.gained(|side, line, _| {
            directives(change, side, line)
                .into_iter()
                .map(|directive| directive.said)
                .collect()
        });
        for (said, count) in net {
            *gained.entry(said).or_insert(0) += count;
        }
    }
    let mut findings = Vec::new();
    for change in judged.changes {
        let Some(path) = change.diff.new_path.as_deref() else {
            continue;
        };
        // The same thing said forty times in one file is one thing to look at.
        let mut unexplained: BTreeMap<String, Vec<u32>> = BTreeMap::new();
        for (line, _) in change.added() {
            for directive in directives(change, &change.after, line) {
                if !directive.explained && gained.get(&directive.said).is_some_and(|net| *net > 0) {
                    unexplained.entry(directive.said).or_default().push(line);
                }
            }
        }
        findings.extend(
            unexplained.iter().filter_map(|(said, lines)| {
                Some(finding(path, *lines.first()?, lines.len(), said))
            }),
        );
    }
    findings
}

/// What a line of shipped code tells the checkers that read it.
fn directives(change: &Change, side: &Side, line: u32) -> Vec<Directive> {
    if side.kind() != FileKind::Prod || side.is_test_line(line) || is_customary(change, side, line)
    {
        return Vec::new();
    }
    let (lang, mask) = (side.lang(), side.mask());
    let remarks = remarks(lang, &mask.comments(line));
    let mut found: Vec<Directive> = remarks
        .iter()
        .filter_map(|remark| {
            let own_reason = in_a_comment(lang, remark)?;
            Some(Directive {
                said: remark.clone(),
                explained: own_reason || is_remarked(lang, &remarks),
            })
        })
        .collect();
    let in_the_code = match lang {
        Lang::TypeScript => cast_to_anything(&mask.code(line)).map(|said| (said, false)),
        Lang::Rust => allowance(mask, line),
        _ => None,
    };
    if let Some((said, own_reason)) = in_the_code {
        found.push(Directive {
            said,
            explained: own_reason || is_remarked(lang, &remarks),
        });
    }
    found
}

/// The remarks a line's comments make, one for each time a comment is opened on
/// it. A line in the middle of a longer comment opens none, and tells no tool
/// anything.
fn remarks(lang: Lang, comments: &str) -> Vec<String> {
    let marker = if lang == Lang::Python { "#" } else { "//" };
    let text = comments.trim();
    let opened = text.starts_with(marker) || text.starts_with("/*");
    if !opened {
        return Vec::new();
    }
    text.split(marker)
        .map(|remark| {
            remark
                .trim()
                .trim_start_matches("/*")
                .trim_end_matches("*/")
                .trim()
                .to_string()
        })
        .filter(|remark| !remark.is_empty())
        .collect()
}

/// Whether some remark on the line speaks to the reader rather than to a tool.
/// A doc comment says what the code is and never why a checker is wrong of it,
/// and it stands on a line of its own.
fn is_remarked(lang: Lang, remarks: &[String]) -> bool {
    remarks
        .iter()
        .any(|remark| in_a_comment(lang, remark).is_none() && holds_a_word(remark))
}

/// Whether a remark is a directive, and where it is one, whether it carries its
/// own reason.
fn in_a_comment(lang: Lang, remark: &str) -> Option<bool> {
    let (first, rest) = remark
        .split_once(char::is_whitespace)
        .unwrap_or((remark, ""));
    let rest = rest.trim();
    match lang {
        Lang::TypeScript | Lang::JavaScript => {
            if let Some(behind) = TYPES_OFF.iter().find_map(|told| remark.strip_prefix(told)) {
                return Some(holds_a_word(behind));
            }
            if first.contains("-disable") || first.ends_with("-ignore") {
                return Some(runs_on(rest));
            }
            let mut told = rest.split([' ', ':']);
            let passes_over = told.next() == Some("ignore")
                && told.next().is_some_and(|what| UNCOUNTED.contains(&what));
            passes_over.then(|| holds_a_word(&told.collect::<Vec<&str>>().join(" ")))
        }
        Lang::Python => {
            if ALONE.contains(&first.split(':').next().unwrap_or(first)) {
                return Some(gives_a_reason(rest));
            }
            let (tool, order) = remark.split_once(':')?;
            if tool.contains(char::is_whitespace) {
                return None;
            }
            let behind = TOLD
                .iter()
                .find_map(|told| order.trim_start().strip_prefix(told))
                .filter(|behind| !behind.starts_with(|next: char| next.is_alphanumeric()))?;
            // Words straight behind it are a reason, or make a sentence of it,
            // `note: ignore the rest`, and neither wants a finding.
            let goes_on = behind.starts_with(char::is_whitespace) && holds_a_word(behind);
            Some(goes_on || gives_a_reason(rest))
        }
        Lang::Go => {
            let name = first.split(':').next().unwrap_or(first);
            if first == "lint:ignore" {
                return Some(rest.split_whitespace().count() > 1);
            }
            ALONE.contains(&name).then(|| gives_a_reason(rest))
        }
        _ => None,
    }
}

/// Whether what stands behind a directive sets a reason off from the codes it
/// names, with a dash or two.
fn gives_a_reason(rest: &str) -> bool {
    ["--", "- "]
        .iter()
        .filter_map(|dash| rest.split_once(dash))
        .any(|(_, reason)| holds_a_word(reason))
}

/// Whether what stands behind a linter's directive goes on past the rules it
/// names, which are set apart with commas. What goes on is a reason, or the
/// rest of a sentence that only opened like a directive.
fn runs_on(rest: &str) -> bool {
    rest.split(',')
        .any(|part| part.split_whitespace().count() > 1)
}

fn holds_a_word(text: &str) -> bool {
    text.split_whitespace().any(is_a_word)
}

/// Whether a run of characters is a word somebody would write in a sentence,
/// rather than the code of a rule or a bracket.
fn is_a_word(token: &str) -> bool {
    let word = token.trim_matches(|c: char| !c.is_alphanumeric());
    word.chars().count() > 1
        && word
            .chars()
            .all(|c| c.is_alphabetic() || c == '\'' || c == '-')
}

/// A cast to the type that fits everything, or through the one that hides what a
/// value is. `as any` in the text of a page, `the same as any other`, goes on
/// into another word, and a cast never does.
fn cast_to_anything(code: &str) -> Option<String> {
    let words: Vec<&str> = code.split_whitespace().collect();
    words.windows(2).enumerate().find_map(|(at, pair)| {
        let [before, target] = pair else {
            return None;
        };
        if *before != "as" {
            return None;
        }
        let name: String = target.chars().take_while(|c| c.is_alphanumeric()).collect();
        let next = words.get(at + 2);
        match name.as_str() {
            "unknown" if *target == "unknown" && next == Some(&"as") => {
                Some("as unknown as".to_string())
            }
            "any" => {
                let goes_on = *target == "any"
                    && next.is_some_and(|next| {
                        *next != "as" && next.starts_with(|c: char| c.is_alphabetic())
                    });
                (!goes_on).then(|| "as any".to_string())
            }
            _ => None,
        }
    })
}

/// An attribute that lets a warning through, whole, however many lines it is
/// written over, and whether it gives its reason.
fn allowance(mask: &Mask, line: u32) -> Option<(String, bool)> {
    let opening = mask.code(line);
    let opening = opening.trim_start();
    if !opening.starts_with("#[") && !opening.starts_with("#![") {
        return None;
    }
    let mut written = String::new();
    let mut depth = 0i64;
    for at in line..=mask.line_count() {
        let code = mask.code(at);
        for character in code.chars() {
            match character {
                '[' => depth += 1,
                ']' => depth -= 1,
                _ => {}
            }
        }
        written.push_str(code.trim());
        if depth <= 0 {
            break;
        }
    }
    let allows = ALLOWING.iter().any(|allowing| {
        written.match_indices(allowing).any(|(at, _)| {
            !written[..at].ends_with(|before: char| before.is_alphanumeric() || before == '_')
        })
    });
    allows.then(|| {
        let explained = written
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .any(|word| word == "reason");
        (written, explained)
    })
}

/// Whether the language's own habits ask for a directive here.
fn is_customary(change: &Change, side: &Side, line: u32) -> bool {
    if side.lang() != Lang::Python {
        return false;
    }
    let mask = side.mask();
    let code = mask.code(line);
    let imports = ["import ", "from "]
        .iter()
        .any(|word| code.trim_start().starts_with(word));
    let hands_on = imports
        && change
            .path()
            .is_some_and(|path| path.rsplit('/').next() == Some("__init__.py"));
    hands_on
        || (1..line).any(|at| {
            let guard = mask.code(at);
            guard.trim_start().starts_with("if ")
                && guard.contains("TYPE_CHECKING")
                && block::block(Lang::Python, mask, at, 0).is_some_and(|block| line <= block.last)
        })
}

fn finding(path: &str, line: u32, times: usize, said: &str) -> Detection {
    let place = match times {
        1 => String::new(),
        times => format!(", on {times} lines of this file, this one first"),
    };
    Detection {
        stamp: Stamp::Rule,
        path: path.to_string(),
        region: Some(Region {
            start_line: line,
            end_line: line,
        }),
        message: Message {
            what: format!("a checker was told to look away: `{said}`{place}."),
            why: "whatever it saw here is still there, and nobody reading the change is told what that was.".to_string(),
            next: "fix what the checker saw, or write the reason beside it on the same line.".to_string(),
        },
        fix: None,
        tally: Some(Tally {
            of: BTreeSet::from([said.to_string()]),
            opening: format!("a checker was told to look away: `{said}` in"),
        }),
    }
}
