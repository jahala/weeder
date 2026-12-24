//! The test cases a file generates rather than writes out.
//!
//! A suite that grows stops declaring its cases one at a time. Three `it` calls
//! become a table and a `for` around one call; three Go tests become one test
//! with a `t.Run` in a range; three Python functions become one function and a
//! list the decorator is handed; three Rust tests become a macro invoked once
//! per line. Nothing is covered less afterwards, and a reader that counts
//! declarations counts the difference as a deletion.
//!
//! So weeder counts the table instead. A declaration written inside a loop stands
//! for one case per entry in what the loop runs over; a test that runs subtests
//! over a table stands for one per entry too; a declaration handed a table by
//! the decorator above it stands for one per entry, as does a case handed its
//! table through `each` or one row at a time by attributes; and a macro whose
//! body carries a test attribute gives one case for each entry it is invoked
//! with.
//!
//! Tables nest, and a declaration runs once for every row of every table
//! around it: a `describe` handed three themes over an `each` handed four pairs
//! runs twelve cases, as does a class handed three themes whose test is handed
//! four, a subtest per theme that runs a subtest per pair, or four rows of cases
//! crossed with three values. A table may also be built from another, spread
//! into it or mapped on its way in, and the entries it reaches are the ones
//! counted.
//!
//! Where the entries cannot be counted, a generated declaration stands for the
//! one case that is written, which is what the file says on its face, and the
//! table it stands under is named, so a rule can tell a count that rests on a
//! table nobody can read from one that does not.
//!
//! Some of those declarations the reader never reports at all: a title that is
//! a variable rather than a literal, a function a decorator stands in front of.
//! Those are read off the lines that declare them, so a case counts whether or
//! not the substrate could name it.
//!
//! What a table does to a declaration it does to every line under it, so the
//! same tables answer how many times a line runs: an assertion inside a loop
//! over three cases is made three times, and one inside a case the table hands
//! three rows is too. [`Runs`] is that answer, and it says so where the entries
//! cannot be counted rather than guessing at them.
//!
//! Everything is read through the syntax mask, so a comma inside a string never
//! ends an entry and a brace inside a comment never opens a table.

pub(in crate::core::suite) mod cursor;
mod declared;
mod loops;
mod nested;
pub(crate) mod tables;

pub use nested::nested_functions;

use crate::core::block::Block;
use crate::core::change::Side;
use crate::core::classify::Lang;
use crate::core::read::TestUnit;
use crate::core::suite::cases::cursor::{closing_of, next_code};
use crate::core::suite::cases::declared::{
    case_attributes, classes, decorated, decorated_declarations, each_tables, macro_bodies,
    macro_generated, row_generated, unseen, Driver, Handed,
};
use crate::core::suite::cases::loops::{loops, Loop};
use crate::core::suite::vocab::Suite;
use crate::core::syntax::Mask;
use std::collections::BTreeSet;

/// The cases a file holds, the generated ones counted by the tables that
/// generate them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Census {
    /// How many cases the file runs, as far as its tables can be counted.
    pub count: usize,
    /// The tables a case was generated from whose entries the file does not
    /// write down, each as the line that opens it reads without its comments
    /// and its spacing, in the order the file opens them. A case under one of
    /// them counts once, which is the least it can run.
    pub uncounted: Vec<String>,
    /// How many cases each declaration runs as, by the line it opens on.
    pub declared: Vec<(u32, usize)>,
}

/// How many cases a file holds, and which of the tables generating them
/// cannot be counted.
#[must_use]
pub fn census(side: &Side) -> Census {
    let lang = side.lang();
    let mask = side.mask();
    let suite = Suite::of(lang, mask);
    let declared: Vec<&TestUnit> = side.tests.cases().collect();
    let around = Around::of(lang, mask);

    let mut tallies: Vec<Tally> = declared
        .iter()
        .map(|case| {
            subtests(mask, &suite, &around.loops, case)
                .unwrap_or_else(|| around.stands_for(mask, case.start_line))
        })
        .collect();
    let each = declared
        .iter()
        .zip(&tallies)
        .map(|(case, tally)| (case.start_line, tally.times))
        .collect();
    tallies.extend(
        unseen(lang, mask, &declared)
            .into_iter()
            .map(|line| around.stands_for(mask, line)),
    );
    let count = tallies
        .iter()
        .fold(0, |total: usize, tally| total.saturating_add(tally.times))
        .saturating_add(macro_generated(lang, mask))
        .saturating_add(row_generated(lang, mask, &declared));
    let opened: BTreeSet<u32> = tallies
        .iter()
        .flat_map(|tally| tally.uncounted.iter().copied())
        .collect();
    Census {
        count,
        uncounted: opened
            .into_iter()
            .map(|line| as_written(mask, line))
            .collect(),
        declared: each,
    }
}

/// How many times the tables around one declaration run it, and the lines
/// opening the ones among them whose entries cannot be counted.
struct Tally {
    times: usize,
    uncounted: Vec<u32>,
}

impl Tally {
    /// A declaration nothing generates: the one case it is written as.
    fn once() -> Tally {
        Tally {
            times: 1,
            uncounted: Vec::new(),
        }
    }

    /// The same declaration run once more for every entry of a table opened on
    /// a line, or, where the entries cannot be counted, run under it all the
    /// same.
    fn by(&mut self, opened: u32, entries: Option<usize>) {
        match entries {
            Some(entries) => self.times = self.times.saturating_mul(entries),
            None => self.uncounted.push(opened),
        }
    }
}

/// A line as the program writes it: without its comments and with its spacing
/// collapsed, so the same table opened on both sides of a change reads the same.
fn as_written(mask: &Mask, line: u32) -> String {
    mask.outside_comments(line)
        .split_whitespace()
        .collect::<Vec<&str>>()
        .join(" ")
}

/// How many times a line runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Times {
    /// Once for each entry of every table that drives it, and once where
    /// nothing does.
    Counted(usize),
    /// Under a loop or a table whose entries the file does not write down, so
    /// the line runs at least once and weeder cannot say how many times more.
    Uncounted,
}

/// The tables that drive the lines of one file: every loop, and every
/// declaration handed rows to run once each.
pub struct Runs {
    drivers: Vec<Driver>,
}

impl Runs {
    /// The tables of one file, read in the grammar of the language that wrote it.
    #[must_use]
    pub fn of(lang: Lang, mask: &Mask) -> Runs {
        let mut drivers: Vec<Driver> = loops(lang, mask)
            .into_iter()
            .map(|opened| Driver {
                first: opened.at,
                last: opened.body.last,
                entries: opened.entries,
            })
            .collect();
        match lang {
            Lang::Python => drivers.extend(decorated_declarations(mask)),
            Lang::TypeScript | Lang::JavaScript => drivers.extend(each_tables(lang, mask)),
            Lang::Rust => {
                drivers.extend(case_attributes(mask));
                drivers.extend(macro_bodies(mask));
            }
            Lang::Go | Lang::Bash | Lang::Other => {}
        }
        Runs { drivers }
    }

    /// How many times the 1-based line runs: the product of the entries of
    /// every table around it.
    #[must_use]
    pub fn times(&self, line: u32) -> Times {
        let mut total: usize = 1;
        for driver in &self.drivers {
            if line < driver.first || driver.last < line {
                continue;
            }
            match driver.entries {
                Some(entries) => total = total.saturating_mul(entries),
                None => return Times::Uncounted,
            }
        }
        Times::Counted(total)
    }
}

/// The tables a declaration can be written under, read once for a file: its
/// loops, the cases and suites handed a table through `each`, and the Python
/// classes, each with the tables its decorators hand it.
struct Around {
    lang: Lang,
    loops: Vec<Loop>,
    handed: Vec<Driver>,
    classes: Vec<(Block, Vec<Handed>)>,
}

impl Around {
    fn of(lang: Lang, mask: &Mask) -> Around {
        Around {
            lang,
            loops: loops(lang, mask),
            handed: match lang {
                Lang::TypeScript | Lang::JavaScript => each_tables(lang, mask),
                _ => Vec::new(),
            },
            classes: match lang {
                Lang::Python => classes(mask),
                _ => Vec::new(),
            },
        }
    }

    /// How many cases one declaration stands for: one for every entry of every
    /// table around it, every loop it is written in, every `each` it or a suite
    /// around it is handed, every decorator above it and above each class it is
    /// declared in, or the one case that is written.
    fn stands_for(&self, mask: &Mask, line: u32) -> Tally {
        let mut tally = Tally::once();
        for opened in self
            .loops
            .iter()
            .filter(|opened| opened.at < line && line <= opened.body.last)
        {
            tally.by(opened.at, opened.entries);
        }
        for table in self
            .handed
            .iter()
            .filter(|table| table.first <= line && line <= table.last)
        {
            tally.by(table.first, table.entries);
        }
        if self.lang == Lang::Python {
            for (opened, entries) in decorated(mask, line) {
                tally.by(opened, entries);
            }
            for (_, tables) in self
                .classes
                .iter()
                .filter(|(body, _)| body.first < line && line <= body.last)
            {
                for (opened, entries) in tables {
                    tally.by(*opened, *entries);
                }
            }
        }
        tally
    }
}

/// How many cases a test runs as subtests over tables: one for every innermost
/// subtest written under a loop inside the case, times the entries of every
/// such loop around it. A test that runs no subtest under a loop is the one
/// case it is written as, and this says nothing about it.
fn subtests(mask: &Mask, suite: &Suite, loops: &[Loop], case: &TestUnit) -> Option<Tally> {
    let inside: Vec<&Loop> = loops
        .iter()
        .filter(|opened| opened.at > case.start_line && opened.body.last <= case.end_line)
        .collect();
    if inside.is_empty() {
        return None;
    }
    let opened: Vec<(u32, u32)> = (case.start_line.saturating_add(1)..=case.end_line)
        .filter_map(|line| {
            let after = suite.subtest_at(mask, line)?;
            let last = match next_code(mask, (line, after)) {
                Some((open, '(')) => closing_of(mask, open).map_or(line, |close| close.0),
                _ => line,
            };
            Some((line, last))
        })
        .collect();
    let mut total: Option<Tally> = None;
    for &(line, last) in &opened {
        let innermost = !opened
            .iter()
            .any(|&(other, _)| line < other && other <= last);
        let around: Vec<&&Loop> = inside
            .iter()
            .filter(|opened| opened.at < line && line <= opened.body.last)
            .collect();
        if !innermost || around.is_empty() {
            continue;
        }
        let mut tally = Tally::once();
        for opened in around {
            tally.by(opened.at, opened.entries);
        }
        let sum = total.get_or_insert(Tally {
            times: 0,
            uncounted: Vec::new(),
        });
        sum.times = sum.times.saturating_add(tally.times);
        sum.uncounted.extend(tally.uncounted);
    }
    total
}
