//! The scan-face detectors, and the level each one reports at.
//!
//! A detector is pure: it reads the tree the face gathered and returns
//! detections stamped with its rule's level or with an override of its own.
//! `evaluate` names each one's rule from this table, settles its level against
//! the config, and drops the rules the config turns off. An override is how R1
//! tells a citation a paragraph vouched for from a name standing on its own.
//! No scan finding blocks whatever level it carries, so what the config decides
//! here is mostly whether a rule runs at all.

use std::collections::{BTreeMap, BTreeSet};

use crate::core::catalogue;
use crate::core::config::Config;
use crate::core::finding::{Detection, Finding};
use crate::core::rules::report;
use crate::core::syntax;
use crate::core::tree::{Tree, TreeFile};

pub mod r1;
pub mod r2;
pub mod r3;
pub mod r4;
pub mod r5;
pub mod r6;
pub mod r7;

type Detector = fn(&Tree, &Config) -> Vec<Detection>;

/// The detectors weeder has on this face, in catalogue order.
const DETECTORS: &[(&str, Detector)] = &[
    ("R1", r1::evaluate),
    ("R2", r2::evaluate),
    ("R3", r3::evaluate),
    ("R4", r4::evaluate),
    ("R5", r5::evaluate),
    ("R6", r6::evaluate),
    ("R7", r7::evaluate),
];

/// Every enabled detector's findings, in catalogue order, at the configured
/// level. `only` narrows the run to the rule ids a caller named; an empty list
/// runs the whole face.
pub fn evaluate(tree: &Tree, config: &Config, only: &[String]) -> Vec<Finding> {
    let mut findings = Vec::new();
    for (id, detect) in DETECTORS {
        if !only.is_empty() && !only.iter().any(|wanted| wanted == id) {
            continue;
        }
        let Some(rule) = catalogue::rule(id) else {
            continue;
        };
        findings.extend(report(rule, config, || detect(tree, config)));
    }
    findings
}

/// Where a word was written: the file, and the 1-based line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Site {
    pub path: String,
    pub line: u32,
}

/// Every identifier the tree's code carries, and where each one is written.
///
/// Only the code counts. A name in a comment is a mention and a name in a
/// string is a message; neither calls anything, so neither keeps a symbol
/// alive. R1 asks a different question, whether the program still carries a
/// name at all, and reads the strings as well.
#[must_use]
pub fn code_words(tree: &Tree) -> BTreeMap<String, Vec<Site>> {
    let mut found: BTreeMap<String, Vec<Site>> = BTreeMap::new();
    for file in tree.code() {
        for (line, text) in code_lines(file) {
            for word in syntax::words(&text) {
                found.entry(word.text.to_string()).or_default().push(Site {
                    path: file.path.clone(),
                    line,
                });
            }
        }
    }
    found
}

/// Each 1-based line of a file with everything that is not code blanked.
#[must_use]
pub fn code_lines(file: &TreeFile) -> Vec<(u32, String)> {
    let mask = file.mask();
    (1..=file.text().lines().count() as u32)
        .map(|line| (line, mask.code(line).into_owned()))
        .collect()
}

/// Every name the tree declares, at any depth.
#[must_use]
pub fn declared_names(tree: &Tree) -> BTreeSet<String> {
    tree.files
        .iter()
        .flat_map(|file| file.outline.flatten())
        .map(|definition| definition.name.clone())
        .collect()
}
