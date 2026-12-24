//! A changed file, and everything a rule reads about it.
//!
//! A detector is pure, so whatever it needs about a file has to arrive as data.
//! That is a [`Change`]: the hunks git wrote, and each side of the change as the
//! face gathered it, the text, what the path classifies as, the tests the file
//! declares and what it defines. The face reads those through the seams; core
//! only ever looks at them, which is what keeps a rule runnable on a diff that
//! never touched a disk.

use std::collections::{BTreeMap, BTreeSet};

use crate::core::classify::{Classification, FileKind, Lang};
use crate::core::diff::{ChangeKind, FileDiff, HunkLine, LineKind};
use crate::core::read::{DefinitionKind, Import, Outline, TestShape};
use crate::core::syntax::Mask;

/// The weight above which a file stops being something anyone reads. G2 reports
/// a file this large as the finding itself, and weeder asks the parser nothing
/// about one: outlining a file no reviewer will open is the most expensive
/// question a run can ask and it answers none anybody had. The lines are still
/// read, so a rule that judges a line judges every line of a file this size too.
pub const READABLE: u64 = 1024 * 1024;

/// Whether a file of this weight is one weeder reads as code rather than one it
/// can only weigh and count the lines of. A side with no file at all reads as
/// code: there is nothing there to be too large.
#[must_use]
pub fn reads_as_code(size: Option<u64>) -> bool {
    size.is_none_or(|weight| weight <= READABLE)
}

/// One side of a change: the file as a ref carries it, or as the tree does.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Side {
    /// The file's text. `None` where this side has no such file, an added file
    /// has no before, a deleted one has no after, and where what it carries is
    /// not text, because weeder judges lines and bytes carry none.
    pub content: Option<String>,
    /// What the path is, or `None` where this side has no file at all.
    pub classification: Option<Classification>,
    /// The tests the file declares, empty where it declares none.
    pub tests: TestShape,
    /// What the file defines, empty where it defines nothing.
    pub outline: Outline,
    /// The import statements the file makes, empty where it makes none.
    pub imports: Vec<Import>,
    /// What the file weighs, or `None` where this side has no file at all. A
    /// side whose bytes are not text still weighs something, which is how a
    /// rule tells "there is no file here" from "there is a file weeder cannot
    /// read a line of".
    pub size: Option<u64>,
    /// Whether this side's bytes hold a NUL, git's own test for a binary file.
    /// A file whose path says it is text is read line by line all the same, and
    /// G2 still reports one that arrives this way: nobody can review it on a
    /// page that shows no lines.
    pub binary: bool,
    /// The file read once as code, comment and literal. The face makes that
    /// pass on the way in and hands the result to every rule, so a file weeder
    /// cannot parse, and one it can, is passed over once however many rules
    /// ask what a line of it is made of.
    pub syntax: Mask,
}

impl Side {
    /// The file's text, or nothing at all where this side has no file.
    #[must_use]
    pub fn text(&self) -> &str {
        self.content.as_deref().unwrap_or_default()
    }

    /// Whether this side is a blob: a file whose bytes are binary and whose path
    /// gave weeder no reason to read them as text, so it has no lines at all.
    #[must_use]
    pub fn is_blob(&self) -> bool {
        self.binary && self.content.is_none()
    }

    /// Whether this side's file is of that kind. A side with no file is nothing.
    #[must_use]
    pub fn is(&self, kind: FileKind) -> bool {
        self.classification
            .as_ref()
            .is_some_and(|classification| classification.kind == kind)
    }

    /// Whether this side's file carries tests: a test file, or a production
    /// file with a test module written inside it.
    #[must_use]
    pub fn holds_tests(&self) -> bool {
        self.is(FileKind::Test)
            || self
                .classification
                .as_ref()
                .is_some_and(|classification| classification.has_inline_tests)
    }

    /// Whether a line belongs to the file's tests: any line of a test file, and
    /// in a production file the lines of a case and of the module its tests are
    /// written in, the helpers beside the cases included.
    #[must_use]
    pub fn is_test_line(&self, line: u32) -> bool {
        if self.is(FileKind::Test) {
            return true;
        }
        self.holds_tests()
            && (self.tests.case_at(line).is_some()
                || self.outline.flatten().into_iter().any(|definition| {
                    definition.kind == DefinitionKind::Module
                        && definition.spans(line)
                        && self.is_built_for_tests(definition.start_line)
                }))
    }

    /// Whether the declaration on a line is compiled for a test build alone, by
    /// an attribute on that line or in the run of them above it.
    fn is_built_for_tests(&self, line: u32) -> bool {
        let gates = |at: u32| self.syntax.code(at).contains("cfg(test");
        gates(line)
            || (1..line)
                .rev()
                .take_while(|above| {
                    let code = self.syntax.code(*above);
                    let code = code.trim();
                    code.is_empty() || code.starts_with("#[")
                })
                .any(gates)
    }

    /// How many cases the file declares.
    #[must_use]
    pub fn case_count(&self) -> usize {
        self.tests.cases().count()
    }

    /// The file read as the language it is written in, as the face scanned it.
    #[must_use]
    pub fn mask(&self) -> &Mask {
        &self.syntax
    }

    /// What this side's file is, or `FileKind::Other` where the side has no
    /// file at all.
    #[must_use]
    pub fn kind(&self) -> FileKind {
        self.classification
            .as_ref()
            .map_or(FileKind::Other, |classification| classification.kind)
    }

    /// The language this side's file is written in, or `Lang::Other` where the
    /// side has no file or weeder reads none.
    #[must_use]
    pub fn lang(&self) -> Lang {
        self.classification
            .as_ref()
            .map_or(Lang::Other, |classification| classification.lang)
    }
}

/// One file the change touched, both sides of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub diff: FileDiff,
    pub before: Side,
    pub after: Side,
}

impl Change {
    /// The path a finding names: where the file is now, or where it was when
    /// the change took it away.
    #[must_use]
    pub fn path(&self) -> Option<&str> {
        self.diff.path()
    }

    /// Whether the change took the file away.
    #[must_use]
    pub fn is_deletion(&self) -> bool {
        self.diff.change == ChangeKind::Deleted
    }

    /// Whether the change brought the file into the repository. A change with
    /// no side before it is one nobody had said yes to until now, whether git
    /// wrote it as a patch or as bytes it could not patch.
    #[must_use]
    pub fn is_addition(&self) -> bool {
        self.diff.old_path.is_none() && self.diff.new_path.is_some()
    }

    /// The definitions the change touched, on either side of it: what somebody
    /// else in the tree was relying on. An import is left out, it names what
    /// this file depends on rather than what depends on this file.
    #[must_use]
    pub fn changed_definitions(&self) -> BTreeSet<String> {
        let added: Vec<u32> = self.added().map(|(line, _)| line).collect();
        let removed: Vec<u32> = self.removed().map(|(line, _)| line).collect();
        let mut names = BTreeSet::new();
        for (side, touched) in [(&self.after, &added), (&self.before, &removed)] {
            for definition in side.outline.flatten() {
                if definition.kind == DefinitionKind::Import || definition.name.is_empty() {
                    continue;
                }
                if touched.iter().any(|line| definition.spans(*line)) {
                    names.insert(definition.name.clone());
                }
            }
        }
        names
    }

    /// The lines the change added, each with the number it takes in the new
    /// file. A line git could not number is not one a finding can point at.
    pub fn added(&self) -> impl Iterator<Item = (u32, &str)> {
        self.lines(LineKind::Added)
            .filter_map(|line| Some((line.0?, line.1)))
    }

    /// The lines the change took out, each with the number it had.
    pub fn removed(&self) -> impl Iterator<Item = (u32, &str)> {
        self.diff
            .hunks
            .iter()
            .flat_map(|hunk| hunk.lines.iter())
            .filter(|line| line.kind == LineKind::Removed)
            .filter_map(|line| Some((line.old_line?, line.text.as_str())))
    }

    /// How many more of each thing the change put in than it took out.
    /// `carried` names what one line holds, asked of the side the line was
    /// read from: a removed line of the base, an added line of the new file.
    /// The lines the change kept are the same on both sides, so the count is
    /// how many more the file holds than it did, and a thing an edit took out
    /// of one line and wrote back on that line or another is not counted.
    pub fn gained<K: Ord>(
        &self,
        mut carried: impl FnMut(&Side, u32, &str) -> Vec<K>,
    ) -> BTreeMap<K, i64> {
        let mut net = BTreeMap::new();
        for (line, text) in self.removed() {
            for thing in carried(&self.before, line, text) {
                *net.entry(thing).or_insert(0) -= 1;
            }
        }
        for (line, text) in self.added() {
            for thing in carried(&self.after, line, text) {
                *net.entry(thing).or_insert(0) += 1;
            }
        }
        net
    }

    /// Where in the new file the change first touched something, so a finding
    /// about the whole file points at the edit rather than at line one of a
    /// file nobody edited there.
    #[must_use]
    pub fn first_edit(&self) -> Option<u32> {
        let added = self.added().map(|(line, _)| line).min();
        let hunks = self
            .diff
            .hunks
            .iter()
            .map(|hunk| hunk.new_start.max(1))
            .min();
        added.or(hunks)
    }

    /// The lines the change rewrote: a removed line and the added line that
    /// took its place.
    ///
    /// git writes a rewrite as a run of removals followed by a run of
    /// additions, and pairs nothing itself. weeder pairs them by their order
    /// inside the run, which is the order an editor made them in: the first
    /// line out is the one the first line in replaced. A run whose two sides
    /// are of different lengths pairs as far as the shorter one goes, and the
    /// rest are additions and removals with no partner.
    #[must_use]
    pub fn replacements(&self) -> Vec<Replacement<'_>> {
        self.runs()
            .iter()
            .flat_map(|run| paired(&run.removed, &run.added))
            .collect()
    }

    /// The rewrites git wrote, each a run of removals and the run of additions
    /// that followed it inside one hunk. A rule that has its own way of telling
    /// which line replaced which reads these rather than the pairs by order.
    #[must_use]
    pub fn runs(&self) -> Vec<Run<'_>> {
        let mut runs = Vec::new();
        for hunk in &self.diff.hunks {
            let mut run = Run::default();
            for line in &hunk.lines {
                match line.kind {
                    LineKind::Removed if run.added.is_empty() => run.removed.push(line),
                    LineKind::Added => run.added.push(line),
                    // Anything else closes the run: a context line, and a
                    // removal that opens the next one.
                    _ => {
                        runs.push(std::mem::take(&mut run));
                        if line.kind == LineKind::Removed {
                            run.removed.push(line);
                        }
                    }
                }
            }
            // A hunk that ends inside a run closes it where its lines run out.
            runs.push(run);
        }
        runs.retain(|run| !run.removed.is_empty() || !run.added.is_empty());
        runs
    }

    fn lines(&self, kind: LineKind) -> impl Iterator<Item = (Option<u32>, &str)> {
        self.diff
            .hunks
            .iter()
            .flat_map(|hunk| hunk.lines.iter())
            .filter(move |line| line.kind == kind)
            .map(|line| (line.new_line, line.text.as_str()))
    }
}

/// The lines one rewrite took out and the lines it put in, in the order git
/// wrote them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Run<'a> {
    pub removed: Vec<&'a HunkLine>,
    pub added: Vec<&'a HunkLine>,
}

impl<'a> Run<'a> {
    /// The run with every line that only moved set aside: a removed line that
    /// comes back the same once its whitespace is set aside takes its copy out
    /// with it. A block that wraps unchanged lines moves each one deeper, and
    /// git writes the move as the old lines out and the new ones in with the
    /// block's opening line first, so paired by place every line would meet
    /// the one written above it.
    #[must_use]
    pub fn rewritten(&self) -> Run<'a> {
        let spaced = |text: &str| text.split_whitespace().collect::<Vec<&str>>().join(" ");
        let mut added: Vec<Option<&'a HunkLine>> = self.added.iter().copied().map(Some).collect();
        let mut removed = Vec::new();
        for line in &self.removed {
            let wanted = spaced(&line.text);
            match added.iter().position(|candidate| {
                candidate.is_some_and(|candidate| spaced(&candidate.text) == wanted)
            }) {
                Some(at) => added[at] = None,
                None => removed.push(*line),
            }
        }
        Run {
            removed,
            added: added.into_iter().flatten().collect(),
        }
    }

    /// The run's lines paired in the order git wrote them.
    #[must_use]
    pub fn pairs(&self) -> Vec<Replacement<'a>> {
        paired(&self.removed, &self.added)
    }
}

/// One line rewritten: the line that went out and the line that came in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replacement<'a> {
    /// The number the removed line had in the old file.
    pub old_line: u32,
    pub removed: &'a str,
    /// The number the added line has in the new file.
    pub new_line: u32,
    pub added: &'a str,
}

/// A run of removals against the run of additions that followed it, paired in
/// the order they were written. A line git could not number is not one a
/// finding can point at, so a pair missing either number is dropped.
fn paired<'a>(removed: &[&'a HunkLine], added: &[&'a HunkLine]) -> Vec<Replacement<'a>> {
    removed
        .iter()
        .zip(added)
        .filter_map(|(out, into)| {
            Some(Replacement {
                old_line: out.old_line?,
                removed: out.text.as_str(),
                new_line: into.new_line?,
                added: into.text.as_str(),
            })
        })
        .collect()
}
