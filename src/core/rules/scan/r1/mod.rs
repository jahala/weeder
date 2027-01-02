//! R1, the docs cite something that no longer exists.
//!
//! Documentation rots by staying still while the tree moves. What a document
//! cites is one of four things, and each has an authority: a path resolves
//! against the tree, a command and its flags resolve against the command's own
//! help, and a symbol resolves against everything the repository carries outside
//! its own prose. weeder reports a citation only where it can name the authority
//! that refused it.
//!
//! Precision is the whole game here. Prose is full of words that would look like
//! a symbol and slashes that would look like a path, so a citation has to be
//! written in a shape that only code is written in before it is resolved at all:
//! a path ending in an extension the repository writes files in, a first word
//! the config named as a command, an identifier carrying an underscore, a case
//! change or a call's parentheses. Everything else is prose, and prose is not
//! this rule's business.
//!
//! A markdown link is two things written together, text and a destination, and
//! only the destination is a claim about the tree. It is resolved from the
//! directory of the document that writes it, the way a reader's click resolves
//! it, and it names one place exactly, never a file of that name somewhere
//! else. A URL and an anchor in the same page are not places in this tree.
//!
//! A path that starts with `./` or `../` says where it is read from, so it is
//! resolved from the document's directory wherever it is written. `./` is also
//! how a command is run from the root, so that one is asked of the root too.
//!
//! A citation is read whole. The `:line` or `:start-end` written on the end of
//! a path is part of what the document claimed, so a path that resolves is
//! still answered: a line past the end of the file is reported with the length
//! the file actually has. And a name is read with the paragraph around it. A
//! sentence that names a file or a directory and then a symbol has pinned that
//! name to that place, so the place answers first and the whole tree second,
//! and the finding names the place a reader should go and look at. A name with
//! nothing beside it is answered by the tree alone and reported as a note,
//! which is how the fifteen findings on the document somebody is reading stay
//! visible above the two hundred on words that were never symbols.
//!
//! One thing weeder cannot see: which repository a sentence is about. A document
//! describing another tool cites that tool's files and names, and they resolve
//! against this tree and fail. The shape tests above cut most of it, a
//! placeholder, an elision, a directory this tree has never had. A name the
//! docs cite on purpose and the tree will never hold, a file written at run
//! time or another program's variable, is the repository's to list in
//! `[docs] external`, and what is left after that is why `[rules] R1 = "off"`
//! exists.

mod citation;
mod name;
mod place;

use super::declared_names;
use crate::core::config::Config;
use crate::core::finding::{Detection, Message, Region, Stamp};
use crate::core::glob;
use crate::core::rules::scan::r1::citation::{citations, Citation, Kind};
use crate::core::rules::scan::r1::name::{
    command_complaint, known_identifiers, symbol_complaint, symbol_name,
};
use crate::core::rules::scan::r1::place::{
    ambiguity, line_complaint, linked, place, Anchor, Place,
};
use crate::core::tree::Tree;

/// The documents a repository states itself in. A path is repository-relative,
/// and `docs/**/*.md` reaches every depth under the directory.
const DOCUMENTS: &[&str] = &["CLAUDE.md", "AGENTS.md", "README.md", "docs/**/*.md"];

/// Whether a path is one of the documents a repository states itself in.
pub(super) fn is_document(path: &str) -> bool {
    DOCUMENTS.iter().any(|pattern| glob::matches(pattern, path))
}

pub fn evaluate(tree: &Tree, config: &Config) -> Vec<Detection> {
    let extensions = tree.extensions();
    let external = &config.doc_external;
    let known = known_identifiers(tree);
    let mut findings = Vec::new();

    for file in &tree.files {
        if !is_document(&file.path) {
            continue;
        }
        let citations = citations(file.text());
        let first_of_this_document = findings.len();
        // The paths first, and every one of them, because what a path resolved
        // to is the authority for the names written beside it. A name read
        // before the paragraph's path had been resolved would be answered by
        // the whole repository when the paragraph had named a smaller place.
        let mut anchors: Vec<Option<Anchor>> = vec![None; citations.len()];
        for (index, citation) in citations.iter().enumerate() {
            let resolved = match citation.kind {
                Kind::Path => place(tree, &file.path, &citation.text, &extensions, external),
                Kind::Link => linked(tree, &file.path, &citation.text),
                Kind::Command | Kind::Symbol => continue,
            };
            match resolved {
                Place::Found(anchor) => {
                    if let Some(complaint) = line_complaint(&anchor, &citation.text) {
                        findings.push(finding(&file.path, citation.line, &complaint));
                    }
                    anchors[index] = Some(anchor);
                }
                Place::Gone(complaint) => {
                    findings.push(finding(&file.path, citation.line, &complaint));
                }
                Place::Ambiguous(paths) => {
                    findings.push(finding(
                        &file.path,
                        citation.line,
                        &ambiguity(&citation.text, &paths),
                    ));
                }
                Place::Prose => {}
            }
        }
        for (index, citation) in citations.iter().enumerate() {
            let unresolved = match &citation.kind {
                Kind::Path | Kind::Link => continue,
                Kind::Command => command_complaint(tree, &citation.text),
                Kind::Symbol
                    if outside(external, &[&citation.text, symbol_name(&citation.text)]) =>
                {
                    continue
                }
                Kind::Symbol => symbol_complaint(
                    &known,
                    anchoring(&citations, &anchors, index),
                    &citation.text,
                ),
            };
            for complaint in unresolved {
                findings.push(finding(&file.path, citation.line, &complaint));
            }
        }
        name_the_way_out(&mut findings[first_of_this_document..]);
    }
    findings
}

/// What a person writes when a document cites somewhere else on purpose: a
/// study of another codebase, a coverage map of the app being rebuilt, a
/// runtime file. R1 cannot tell those from a stale reference, so the first of
/// a document's findings says how to tell it, once, rather than every finding
/// repeating it (#102, #86).
const ELSEWHERE: &str = " if this document describes code outside this repository, turn R1 off under its path with `[[overrides]]`; name a file or variable that lives outside the tree in `[docs] external`.";

fn name_the_way_out(document: &mut [Detection]) {
    let first = document
        .iter_mut()
        .min_by_key(|detection| detection.region.as_ref().map(|region| region.start_line));
    if let Some(first) = first {
        first.message.next.push_str(ELSEWHERE);
    }
}

/// The place a name is answerable to: the path citation standing nearest to it.
///
/// A sentence names a file and then says what is in it, or says what is in a
/// file and then names it, so either side of the same line will do. Failing
/// that, the last path the section resolved is what the paragraph is still
/// about. A heading ends that, and a path that resolves to nothing anchors
/// nothing, because a place that is not there cannot answer for a name.
fn anchoring<'a>(
    citations: &[Citation],
    anchors: &'a [Option<Anchor<'a>>],
    index: usize,
) -> Option<&'a Anchor<'a>> {
    let here = &citations[index];
    let anchored = |at: &usize| anchors[*at].is_some();
    let before = || (0..index).rev();
    let after = || index + 1..citations.len();
    before()
        .find(|at| citations[*at].line == here.line && anchored(at))
        .or_else(|| after().find(|at| citations[*at].line == here.line && anchored(at)))
        .or_else(|| before().find(|at| citations[*at].section == here.section && anchored(at)))
        .and_then(|at| anchors[at].as_ref())
}

/// What could not be resolved, and against what.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Complaint {
    /// How loudly this one is worth saying. A citation whose paragraph pinned
    /// it to a place is a claim weeder can hold to that place; a name standing
    /// on its own is answered by the whole repository, and prose writes those
    /// by the hundred, so it is reported and left quiet.
    pub(super) stamp: Stamp,
    pub(super) what: String,
    pub(super) why: String,
    pub(super) next: String,
}

fn finding(path: &str, line: u32, complaint: &Complaint) -> Detection {
    Detection {
        stamp: complaint.stamp,
        path: path.to_string(),
        region: Some(Region {
            start_line: line,
            end_line: line,
        }),
        message: Message {
            what: complaint.what.clone(),
            why: complaint.why.clone(),
            next: complaint.next.clone(),
        },
        fix: None,
        tally: None,
    }
}

/// Whether `[docs] external` covers a citation, given the forms it can be
/// read in: a path whole and by its file name, a symbol whole and by its last
/// segment. An entry is a glob, so a plain name matches itself, and an entry
/// that names a directory covers everything under it.
pub(super) fn outside(external: &[String], forms: &[&str]) -> bool {
    external.iter().any(|entry| {
        let entry = entry.trim().trim_end_matches('/');
        let under = format!("{entry}/**");
        forms
            .iter()
            .any(|form| glob::matches(entry, form) || glob::matches(&under, form))
    })
}
