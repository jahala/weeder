//! What the rules read besides the change itself, each gathered once.
//!
//! A walk of the repository is the one expensive thing a check does, so everything
//! here is read only where a rule has a question for it.

use crate::core::change::{self, Change};
use crate::core::classify::{classify_file, FileKind};
use crate::core::collection;
use crate::core::glob;
use crate::core::hierarchy::{self, Hierarchy};
use crate::core::program;
use crate::core::read::CallerSite;
use crate::core::rules;
use crate::core::settings;
use crate::core::suite::retired::Elsewhere;
use crate::core::syntax::Mask;
use crate::faces::read::{blobs, readable, Source};
use crate::seams::reader;
use std::collections::BTreeSet;
use std::path::Path;

/// The changed files written in a language weeder carries no rules for, which
/// no detector judged a line of.
pub(super) fn unread_paths(changes: &[Change]) -> Vec<&str> {
    changes
        .iter()
        .filter_map(Change::path)
        .filter(|path| reader::is_unread_code(Path::new(path)))
        .collect()
}

/// What this change does to what the runner collects. The whole repository is
/// read for its suites, the changed files for the settings that decide about
/// them, and what comes back is narrowed to the lines the change itself wrote.
pub(super) fn collection(changes: &[Change], paths: &[String]) -> collection::Collection {
    let read: Vec<settings::File<'_>> = changes
        .iter()
        .filter_map(|change| {
            Some(settings::File {
                path: change.diff.new_path.as_deref()?,
                kind: change.after.kind(),
                lang: change.after.lang(),
                mask: change.after.mask(),
            })
        })
        .collect();
    collection::written_by(&collection::uncollected(&read, paths), changes)
}

/// Where the definitions of the out-of-scope files are called from, and the
/// names the rules asked about besides: what the change exported, for S4. Only
/// those are asked about, in one walk: a walk of the tree is the one expensive
/// thing a check does, and with nothing to ask there is no walk.
pub(super) fn callers(
    root: &Path,
    changes: &[Change],
    scope: &[String],
) -> Result<Vec<CallerSite>, String> {
    let mut symbols: BTreeSet<String> = changes
        .iter()
        .filter(|change| {
            change
                .path()
                .is_some_and(|path| !glob::matches_any(scope, path))
        })
        .flat_map(Change::changed_definitions)
        .collect();
    symbols.extend(rules::check::symbols_in_question(changes));
    reader::callers(&symbols, root).map_err(|error| error.to_string())
}

/// What the tree is built out of, for the types the change left an unfinished
/// signal inside.
///
/// Reading a repository is the one expensive thing a check can do, so it happens
/// only where a rule has a question for it: a change that leaves no unfinished
/// signal inside a method reads nothing here at all. What is read is read from
/// where the change is being judged, so an override weeder credits is one the
/// same state carries, and only from the files written in a language whose
/// declarations say what a type is built on. A file whose bytes do not spell one
/// of the names asked about is passed over before the parser is asked anything,
/// which is what keeps the walk to the handful of files that can answer.
pub(super) fn hierarchy(
    root: &Path,
    after: &Source,
    changes: &[Change],
    paths: &[String],
) -> Result<Hierarchy, String> {
    let wanted = rules::check::types_in_question(changes);
    if wanted.is_empty() {
        return Ok(Hierarchy::default());
    }
    // The index lists what a commit would carry; a file this run judges and git
    // has never been told about is in no listing and is read here all the same.
    let mut named: BTreeSet<&str> = paths.iter().map(String::as_str).collect();
    named.extend(
        changes
            .iter()
            .filter_map(|change| change.diff.new_path.as_deref()),
    );
    let named: Vec<&str> = named
        .into_iter()
        .filter(|path| hierarchy::states_its_bases(reader::language(Path::new(path))))
        .collect();

    let mut tree = Hierarchy::default();
    for (path, blob) in named
        .iter()
        .zip(blobs(root, after, &named).map_err(|error| error.to_string())?)
    {
        let Some(content) = blob.and_then(|blob| readable(path, &blob)) else {
            continue;
        };
        if !change::reads_as_code(Some(content.len() as u64))
            || !wanted.iter().any(|name| content.contains(name.as_str()))
        {
            continue;
        }
        let classification = classify_file(path, &content);
        let mask = Mask::of(classification.lang, &content);
        if hierarchy::is_entry(path) {
            for stated in hierarchy::stated_in(&wanted, &mask) {
                tree.exported
                    .entry(stated)
                    .or_insert_with(|| (*path).to_string());
            }
        }
        let outline = reader::outline(Path::new(path), &content);
        // A test file's own subclasses fill no contract in. A production file
        // that carries an inline test module is still a production file, and
        // what it declares is what the program is built out of; discounting the
        // whole of it for the module at the bottom would be the false block this
        // reading was written to take away.
        tree.derived.extend(hierarchy::derived_in(
            &wanted,
            classification.lang,
            classification.kind == FileKind::Test,
            &outline,
            &mask,
        ));
    }
    Ok(tree)
}

/// The workflows the tree holds that the change did not touch, read where the
/// state is being judged, and only where a change took something out of a
/// workflow: a check it took out of one may still run in another, and that is
/// the one question these files answer. Every other change reads none of them.
pub(super) fn workflows(
    root: &Path,
    after: &Source,
    changes: &[Change],
    paths: &[String],
) -> Result<Vec<rules::check::c4::Workflow>, String> {
    if !rules::check::reads_workflows(changes) {
        return Ok(Vec::new());
    }
    let touched: BTreeSet<&str> = changes.iter().filter_map(Change::path).collect();
    let named: Vec<&str> = paths
        .iter()
        .map(String::as_str)
        .filter(|path| rules::check::c4::is_workflow(path) && !touched.contains(path))
        .collect();
    let mut read = Vec::new();
    for (path, blob) in named
        .iter()
        .zip(blobs(root, after, &named).map_err(|error| error.to_string())?)
    {
        let Some(content) = blob.and_then(|blob| readable(path, &blob)) else {
            continue;
        };
        read.push(rules::check::c4::Workflow {
            path: (*path).to_string(),
            syntax: Mask::of(classify_file(path, "").lang, &content),
        });
    }
    Ok(read)
}

/// What the production files the change left alone still say of the names it
/// took out, read where the state is being judged, and only where an assertion
/// left with them: a name another file still reads has not gone.
pub(super) fn elsewhere(
    root: &Path,
    after: &Source,
    changes: &[Change],
    paths: &[String],
    helpers: &[String],
) -> Result<Elsewhere, String> {
    let mut found = Elsewhere::of(rules::check::names_in_question(changes, helpers));
    if found.is_settled() {
        return Ok(found);
    }
    let touched: BTreeSet<&str> = changes.iter().filter_map(Change::path).collect();
    let named: Vec<&str> = paths
        .iter()
        .map(String::as_str)
        .filter(|path| !touched.contains(path) && classify_file(path, "").kind == FileKind::Prod)
        .collect();
    for (path, blob) in named
        .iter()
        .zip(blobs(root, after, &named).map_err(|error| error.to_string())?)
    {
        if let Some(text) = blob.and_then(|blob| readable(path, &blob)) {
            found.read(classify_file(path, "").lang, &text);
        }
        if found.is_settled() {
            break;
        }
    }
    Ok(found)
}

/// The files the repository's manifests run as programs, read where the state
/// is being judged, and only where a change added a print one of them could
/// answer for.
pub(super) fn programs(
    root: &Path,
    after: &Source,
    changes: &[Change],
    paths: &[String],
) -> Result<BTreeSet<String>, String> {
    if !rules::check::asks_for_programs(changes) {
        return Ok(BTreeSet::new());
    }
    let manifests: Vec<&str> = paths
        .iter()
        .map(String::as_str)
        .filter(|path| program::is_manifest(path))
        .collect();
    let mut run = BTreeSet::new();
    for (path, blob) in manifests
        .iter()
        .zip(blobs(root, after, &manifests).map_err(|error| error.to_string())?)
    {
        if let Some(text) = blob.and_then(|blob| readable(path, &blob)) {
            run.extend(program::run_by(path, &text));
        }
    }
    Ok(run)
}
