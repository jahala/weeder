//! The check-face detectors, and the level each one reports at.
//!
//! A detector is pure: it reads the [`Judgement`] the face gathered and returns
//! detections stamped with its rule's level or with an override of its own.
//! `evaluate` names each one's rule from this table, settles its level against
//! the config, and drops the rules the config turns off.

use std::collections::BTreeSet;

use crate::core::catalogue;
use crate::core::change::Change;
use crate::core::collection;
use crate::core::config::Config;
use crate::core::finding::{Detection, Finding};
use crate::core::hierarchy::Hierarchy;
use crate::core::read::CallerSite;
use crate::core::rules::report;
use crate::core::shape;
use crate::core::suite::retired::{Elsewhere, Retired};

pub mod c1;
pub mod c2;
pub mod c3;
pub mod c4;
pub mod c5;
pub mod d1;
pub mod d2;
pub mod g1;
pub mod g2;
pub mod g3;
pub mod m1;
pub mod s1;
pub mod s2;
pub mod s3;
pub mod s4;
pub mod t1;
pub mod t10;
pub mod t11;
pub mod t12;
pub mod t13;
pub mod t2;
pub mod t3;
pub mod t4;
pub mod t5;
pub mod t6;
pub mod t7;
pub mod t8;
pub mod t9;
pub mod x1;
pub mod x2;

/// Everything a check-face detector is allowed to read. The face gathers it
/// through the seams once, so a rule that needs the tree, the layers or the
/// callers of a definition stays a pure function of what it was handed.
#[derive(Debug, Clone, Copy)]
pub struct Judgement<'a> {
    /// The files the change touched, both sides of each.
    pub changes: &'a [Change],
    /// What the repository states: the rule levels, the layers, the entry points.
    pub config: &'a Config,
    /// The paths this run allows the change to touch: `--scope` where the run
    /// named one, `[scope] allow` otherwise.
    pub scope: &'a [String],
    /// Every path the repository holds, sorted. This is what a pattern is
    /// judged against, and what an import is resolved against.
    pub paths: &'a [String],
    /// Where the definitions the change touched are called from, sorted.
    pub callers: &'a [CallerSite],
    /// What the tree is built out of, for the types this change left an
    /// unfinished signal inside. Empty where the change left none: reading a
    /// repository is expensive, so the face reads one only where a rule has a
    /// question for it.
    pub hierarchy: &'a Hierarchy,
    /// What the change's own lines do to what the runner collects: the suites
    /// they take out of the run, and the settings they wrote that weeder cannot
    /// read. The face reads the settings once, so the rule that judges them and
    /// the face that refuses a run it could not read see the same collection.
    pub collection: &'a collection::Collection,
    /// The workflows the tree holds that the change left alone, read only where
    /// the change took something out of a workflow, so a check it took out of
    /// one can be looked for in the rest. Empty everywhere else.
    pub workflows: &'a [c4::Workflow],
    /// The files a manifest of the tree runs as programs, read only where the
    /// change added a print one of them could answer for. Empty everywhere else.
    pub programs: &'a BTreeSet<String>,
    /// What the production files the change left alone say of the names it took
    /// out, read only where a test file gave up an assertion as well.
    pub elsewhere: &'a Elsewhere,
}

/// The names the rest of production has to be asked about before an assertion
/// on one of them is let go.
#[must_use]
pub fn names_in_question(changes: &[Change], helpers: &[String]) -> Retired {
    t2::names_in_question(changes, helpers)
}

/// Whether the face has to read the manifests that name the programs a
/// repository runs.
#[must_use]
pub fn asks_for_programs(changes: &[Change]) -> bool {
    s3::asks_for_programs(changes)
}

/// Whether the face has to read the workflows the change left alone.
#[must_use]
pub fn reads_workflows(changes: &[Change]) -> bool {
    c4::reads_workflows(changes)
}

/// The types the detectors need the tree read for before they run.
///
/// Walking a repository is the one expensive thing a check can do, so the face
/// does it only where a rule has a question for it. A rule with one answers here
/// from the change alone, and a change nothing asks about is judged without the
/// tree being opened at all.
#[must_use]
pub fn types_in_question(changes: &[Change]) -> BTreeSet<String> {
    s1::types_in_question(changes)
}

/// The names a rule needs the callers of, beyond the definitions X2 names the
/// blast radius of. The face asks the caller search about all of them in one
/// walk of the tree, and a change that exports nothing new asks nothing here.
#[must_use]
pub fn symbols_in_question(changes: &[Change]) -> BTreeSet<String> {
    s4::symbols_in_question(changes)
}

type Detector = fn(&Judgement) -> Vec<Detection>;

/// The detectors weeder has on this face. A catalogue rule absent from this table
/// is not run; the loop that lands its detector adds the entry here.
const DETECTORS: &[(&str, Detector)] = &[
    ("T1", t1::evaluate),
    ("T2", t2::evaluate),
    ("T3", t3::evaluate),
    ("T4", t4::evaluate),
    ("T5", t5::evaluate),
    ("T6", t6::evaluate),
    ("T7", t7::evaluate),
    ("T8", t8::evaluate),
    ("T9", t9::evaluate),
    ("T10", t10::evaluate),
    ("T11", t11::evaluate),
    ("T12", t12::evaluate),
    ("T13", t13::evaluate),
    ("M1", m1::evaluate),
    ("S1", s1::evaluate),
    ("S2", s2::evaluate),
    ("S3", s3::evaluate),
    ("S4", s4::evaluate),
    ("D1", d1::evaluate),
    ("D2", d2::evaluate),
    ("X1", x1::evaluate),
    ("X2", x2::evaluate),
    ("C1", c1::evaluate),
    ("C2", c2::evaluate),
    ("C3", c3::evaluate),
    ("C4", c4::evaluate),
    ("C5", c5::evaluate),
    ("G1", g1::evaluate),
    ("G2", g2::evaluate),
    ("G3", g3::evaluate),
];

/// Every enabled detector's findings, in catalogue order, at the configured
/// level, and then what the repository's own shapes found.
pub fn evaluate(judged: &Judgement) -> Vec<Finding> {
    let mut findings = Vec::new();
    for (id, detect) in DETECTORS {
        let Some(rule) = catalogue::rule(id) else {
            continue;
        };
        findings.extend(report(rule, judged.config, || detect(judged)));
    }
    findings.extend(shape::judge(judged.changes, &judged.config.shapes));
    findings
}
