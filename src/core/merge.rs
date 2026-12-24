//! What a merge was handed, where git could not finish it alone.
//!
//! weeder judges a merge against the merge git makes of the same parents, so
//! that everything either side did is already there and only what the merge
//! itself did is left to judge (#204). Where the two sides changed the same
//! lines git writes a conflict instead of an answer, and this says what each
//! conflict leaves settled: the lines a resolution was handed and may not lose.

use std::collections::{BTreeMap, BTreeSet};

/// How git opens, divides and closes a conflict written in its diff3 style.
const OURS: u8 = b'<';
const BASE: u8 = b'|';
const THEIRS: u8 = b'=';
const END: u8 = b'>';

/// A file git left in conflict, with every conflict replaced by what it leaves
/// settled. `ours` and `theirs` are the names git was given for the two sides,
/// which is what tells a conflict it wrote from text that looks like one, and
/// `result` is the file the merge ended in.
#[must_use]
pub fn settled(conflicted: &[u8], ours: &str, theirs: &str, result: &[u8]) -> Vec<u8> {
    let lines = split(conflicted);
    let result = split(result);
    let mut kept = Vec::with_capacity(conflicted.len());
    let mut at = 0;
    while at < lines.len() {
        if let Some((conflict, after)) = conflict(&lines, at, ours, theirs) {
            kept.extend(conflict.settled(&result).concat());
            at = after;
        } else {
            kept.extend_from_slice(lines[at]);
            at += 1;
        }
    }
    kept
}

/// The three readings of one stretch of a file.
struct Conflict<'a> {
    ours: &'a [&'a [u8]],
    base: &'a [&'a [u8]],
    theirs: &'a [&'a [u8]],
}

impl<'a> Conflict<'a> {
    /// What each side added to the base and neither took from the other stands
    /// whole. Where both changed what was there, or both added a version of one
    /// thing, as a branch does beside the squash of its own earlier work, either
    /// answer is a person's to give: the side the result took whole was judged
    /// on its own branch, and otherwise only the lines both hold are settled.
    fn settled(&self, result: &[&[u8]]) -> Vec<&'a [u8]> {
        let by_ours = beyond(self.ours, self.base);
        let by_theirs = beyond(self.theirs, self.base);
        if !share_a_word(&by_ours, &by_theirs) {
            if beyond(self.base, self.theirs).is_empty() {
                return joined(self.ours, &by_theirs);
            }
            if beyond(self.base, self.ours).is_empty() {
                return joined(self.theirs, &by_ours);
            }
        }
        for side in [self.ours, self.theirs] {
            if !side.is_empty() && result.windows(side.len()).any(|taken| taken == side) {
                return side.to_vec();
            }
        }
        beyond(self.ours, &beyond(self.ours, self.theirs))
    }
}

fn split(text: &[u8]) -> Vec<&[u8]> {
    text.split_inclusive(|byte| *byte == b'\n').collect()
}

/// Whether two additions hold a line in common that says something. A brace or
/// an empty line closes any two blocks, and makes them no kin.
fn share_a_word(one: &[&[u8]], other: &[&[u8]]) -> bool {
    let other: BTreeSet<&[u8]> = other.iter().copied().collect();
    one.iter()
        .any(|line| line.iter().any(u8::is_ascii_alphanumeric) && other.contains(line))
}

fn joined<'a>(first: &[&'a [u8]], second: &[&'a [u8]]) -> Vec<&'a [u8]> {
    first.iter().chain(second).copied().collect()
}

/// The lines of one side that the other has no match for, each line of the
/// other answering for one.
fn beyond<'a>(side: &[&'a [u8]], other: &[&[u8]]) -> Vec<&'a [u8]> {
    let mut left: BTreeMap<&[u8], usize> = BTreeMap::new();
    for line in other {
        *left.entry(line).or_default() += 1;
    }
    side.iter()
        .filter(|line| match left.get_mut(**line) {
            Some(count) if *count > 0 => {
                *count -= 1;
                false
            }
            _ => true,
        })
        .copied()
        .collect()
}

/// The conflict that opens at this line, and the line after it closes.
fn conflict<'a>(
    lines: &'a [&'a [u8]],
    at: usize,
    ours: &str,
    theirs: &str,
) -> Option<(Conflict<'a>, usize)> {
    let width = lines[at].iter().take_while(|byte| **byte == OURS).count();
    if width == 0 || !marks(lines[at], OURS, width, Some(ours)) {
        return None;
    }
    let next = |from: usize, byte: u8, name: Option<&str>| {
        (from..lines.len()).find(|line| marks(lines[*line], byte, width, name))
    };
    let base = next(at + 1, BASE, None)?;
    let middle = next(base + 1, THEIRS, None)?;
    let end = next(middle + 1, END, Some(theirs))?;
    Some((
        Conflict {
            ours: &lines[at + 1..base],
            base: &lines[base + 1..middle],
            theirs: &lines[middle + 1..end],
        },
        end + 1,
    ))
}

/// Whether a line is a marker of this width, naming this side where one is
/// asked for. git writes a renamed side as its name, a colon and the path.
fn marks(line: &[u8], byte: u8, width: usize, name: Option<&str>) -> bool {
    let run = line.iter().take_while(|found| **found == byte).count();
    let rest = line[run..].trim_ascii();
    run == width
        && name.is_none_or(|name| {
            rest.strip_prefix(name.as_bytes())
                .is_some_and(|after| after.is_empty() || after.starts_with(b":"))
        })
}

#[cfg(test)]
mod tests {
    use super::settled;

    /// A conflict the way git writes one, between two lines nobody changed.
    fn file(ours: &str, base: &str, theirs: &str) -> String {
        let mark = |byte: &str| byte.repeat(7);
        format!(
            "first\n{} one\n{ours}{} base\n{base}{}\n{theirs}{} two\nlast\n",
            mark("<"),
            mark("|"),
            mark("="),
            mark(">")
        )
    }

    fn of(ours: &str, base: &str, theirs: &str) -> String {
        resolved(ours, base, theirs, "first\nlast\n")
    }

    /// The same, where the merge ended in this file.
    fn resolved(ours: &str, base: &str, theirs: &str, result: &str) -> String {
        let conflicted = file(ours, base, theirs);
        let text = settled(conflicted.as_bytes(), "one", "two", result.as_bytes());
        String::from_utf8(text).expect("the lines it was given")
    }

    #[test]
    fn two_additions_at_one_place_are_both_settled() {
        assert_eq!(of("a\n", "", "b\n"), "first\na\nb\nlast\n");
    }

    #[test]
    fn a_removal_stands_beside_the_other_sides_addition() {
        assert_eq!(of("old\nnew\n", "old\n", ""), "first\nnew\nlast\n");
        assert_eq!(of("", "old\n", "old\nnew\n"), "first\nnew\nlast\n");
    }

    #[test]
    fn where_both_sides_changed_a_line_only_what_they_share_is_settled() {
        assert_eq!(
            of("same\nfive\n", "same\nsix\n", "same\nseven\n"),
            "first\nsame\nlast\n"
        );
    }

    #[test]
    fn two_versions_of_one_addition_are_one_and_not_both() {
        let (early, late) = ("it a\n  five\n}\n", "it a\n  six\n}\n");
        assert_eq!(of(late, "", early), "first\nit a\n}\nlast\n");
        assert_eq!(
            of("a\n}\n", "", "b\n}\n"),
            "first\na\n}\nb\n}\nlast\n",
            "a brace is a line two strangers share"
        );
    }

    #[test]
    fn a_side_the_result_took_whole_is_settled_as_it_took_it() {
        let took = |result: &str| resolved("same\nfive\n", "six\n", "same\nseven\n", result);
        assert_eq!(
            took("first\nsame\nseven\nlast\n"),
            "first\nsame\nseven\nlast\n"
        );
        assert_eq!(
            took("first\nsame\nfive\nlast\n"),
            "first\nsame\nfive\nlast\n"
        );
        assert_eq!(took("first\nsame\neight\nlast\n"), "first\nsame\nlast\n");
    }

    #[test]
    fn a_conflict_as_long_as_a_lockfile_is_read_in_one_pass() {
        let side = |name: &str| {
            (0..60_000)
                .map(|line| format!("{name} {line}\n"))
                .collect::<String>()
        };
        let (ours, theirs) = (side("ours"), side("theirs"));
        let settled = of(&ours, "", &theirs);
        assert_eq!(settled.lines().count(), 120_002);
    }

    #[test]
    fn a_conflict_nobody_was_named_in_is_the_files_own_text() {
        let text = file("a\n", "", "b\n");
        assert_eq!(
            settled(text.as_bytes(), "HEAD", "two", b""),
            text.as_bytes()
        );
        let open = text.split_inclusive('\n').take(3).collect::<String>();
        assert_eq!(settled(open.as_bytes(), "one", "two", b""), open.as_bytes());
    }
}
