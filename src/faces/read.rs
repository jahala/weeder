//! Reading a changed file into the two sides a rule judges.
//!
//! This is the one place weeder touches a file for the rules: its bytes, what the
//! classifier makes of its path, the one scan of its text and the reader's outline
//! of it. A detector is handed the result and reads nothing else.

use crate::core::change::{self, Change, Side};
use crate::core::classify::{classify_file, reads_as_text, FileKind};
use crate::core::diff::FileDiff;
use crate::core::read::TestShape;
use crate::core::syntax::Mask;
use crate::seams::git::{Blob, GitError};
use crate::seams::{git, reader};
use std::path::Path;

/// Where a version of a file is to be found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// A commit, by whatever name the caller gave it.
    Reference(String),
    /// The index: what a commit would carry.
    Index,
    /// The working tree, as it sits on disk.
    Tree,
}

/// Each changed file with both of its sides read: the text, what the path is,
/// and what the reader makes of the inside of it. This is the one place weeder
/// touches a file for the rules, so a detector stays pure and testable whole.
///
/// Both sides of every file are read in one question to the seam rather than
/// one question per file: a fifty-file change costs a handful of processes
/// instead of a hundred, and a person waiting on a commit feels the difference.
pub fn gather(
    root: &Path,
    base: &str,
    after: &Source,
    judged: Vec<FileDiff>,
) -> Result<Vec<Change>, String> {
    let before_paths: Vec<Option<&str>> =
        judged.iter().map(|diff| diff.old_path.as_deref()).collect();
    let after_paths: Vec<Option<&str>> =
        judged.iter().map(|diff| diff.new_path.as_deref()).collect();
    let before = sides(
        root,
        &Source::Reference(base.to_string()),
        &before_paths,
        &vec![Base::Other; judged.len()],
    )?;
    let bases: Vec<Base> = before
        .iter()
        .map(|side| {
            if side.size.is_some() && !side.binary {
                Base::Text
            } else {
                Base::Other
            }
        })
        .collect();
    let after = sides(root, after, &after_paths, &bases)?;
    Ok(judged
        .into_iter()
        .zip(before)
        .zip(after)
        .map(|((diff, before), after)| {
            // git is asked for the text of every change, so no attribute can
            // hide a hunk. A blob's hunks are its bytes cut at every newline,
            // which nobody wrote as lines, so a change whose side is a blob is
            // judged as the blob it is, the way git would have written it.
            let judged_side = if diff.new_path.is_some() {
                &after
            } else {
                &before
            };
            let diff = if judged_side.is_blob() {
                diff.without_lines()
            } else {
                diff
            };
            Change {
                diff,
                before,
                after,
            }
        })
        .collect())
}

/// One side of each of these files, in the order they were asked for. A side
/// with no file is nothing to read at all, and keeps its place in the answer.
/// Each path comes with what its base says about reading it.
fn sides(
    root: &Path,
    source: &Source,
    paths: &[Option<&str>],
    bases: &[Base],
) -> Result<Vec<Side>, String> {
    let named: Vec<&str> = paths.iter().flatten().copied().collect();
    let mut read = blobs(root, source, &named)
        .map_err(|error| error.to_string())?
        .into_iter();
    paths
        .iter()
        .zip(bases)
        .map(|(path, base)| match path {
            None => Ok(Side::default()),
            Some(path) => {
                let blob = read
                    .next()
                    .ok_or_else(|| format!("git answered for fewer files than weeder asked about, and {path} was one of them. report it with the change that caused it."))?;
                Ok(blob.map_or_else(Side::default, |blob| side(path, &blob, *base)))
            }
        })
        .collect()
}

/// The bytes each path holds where the caller is looking. The index and a ref
/// are questions for git, and both answer for as many paths as they are asked
/// about at once; the working tree is a question for the filesystem, which has
/// no process to start.
pub(crate) fn blobs(
    root: &Path,
    source: &Source,
    paths: &[&str],
) -> Result<Vec<Option<Blob>>, GitError> {
    match source {
        Source::Reference(reference) => git::files_at_ref(root, reference, paths),
        Source::Index => git::files_in_index(root, paths),
        Source::Tree => paths
            .iter()
            .map(|path| git::file_in_tree(root, path))
            .collect(),
    }
}

/// A file's bytes as the text a rule reads, or `None` where they carry no lines.
///
/// A file whose path says it is text is read as text whatever its bytes hold:
/// git takes one NUL for a binary file, and a NUL in a comment must not be how a
/// stub or a secret goes unread. Any other file with a NUL in it is the blob it
/// looks like. A byte that is not utf-8 is replaced, as everywhere weeder reads a
/// file, because a rule matches ascii shapes.
pub(crate) fn readable(path: &str, blob: &Blob) -> Option<String> {
    (!blob.is_binary() || reads_as_text(path)).then(|| lossy(blob))
}

/// The bytes as text, every byte that is not utf-8 replaced.
fn lossy(blob: &Blob) -> String {
    String::from_utf8_lossy(&blob.bytes).into_owned()
}

/// What a file's base says about reading its other side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Base {
    /// The base held this file as text, so its other side is read as text
    /// whatever its bytes now hold: a NUL that arrives in a text file is a
    /// change to a text file, and G3 names the line it arrived on.
    Text,
    /// The base had no such file, held it as a blob, or is this side itself.
    Other,
}

/// One side of one file, as the bytes git handed over. A file whose bytes are
/// not text has no lines for a rule to judge, and still has a path and a
/// weight, which is what G2 asks about.
pub(crate) fn side(path: &str, blob: &Blob, base: Base) -> Side {
    let (size, binary) = (Some(blob.size()), blob.is_binary());
    let read = match base {
        Base::Text => Some(lossy(blob)),
        Base::Other => readable(path, blob),
    };
    let Some(content) = read else {
        return Side {
            classification: Some(classify_file(path, "")),
            size,
            binary,
            ..Side::default()
        };
    };

    let classification = classify_file(path, &content);
    let file = Path::new(path);
    // The one scan of the file's bytes: what every rule that asks whether a
    // line is code, a comment or a literal reads, so none of them scans it
    // again. A file too large to parse is still a file whose lines are judged.
    let syntax = Mask::of(classification.lang, &content);
    // A file past the weight anyone reads is weighed and counted rather than
    // parsed. G2 reports the file itself, and asking the parser to outline a
    // blob nobody will open costs more than every rule in the run together.
    if !change::reads_as_code(size) {
        return Side {
            content: Some(content),
            classification: Some(classification),
            size,
            binary,
            syntax,
            ..Side::default()
        };
    }
    let tests = if classification.kind == FileKind::Test || classification.has_inline_tests {
        reader::test_shape(file, &content)
    } else {
        TestShape::default()
    };
    // Every side is outlined, test file and production file alike: a rule that
    // asks what a rename did to a case, or which unit a double stands in for,
    // is asking about a declaration on whichever side of the suite it sits.
    let outline = reader::outline(file, &content);
    let imports = reader::imports(file, &content);
    Side {
        content: Some(content),
        classification: Some(classification),
        tests,
        outline,
        imports,
        size,
        binary,
        syntax,
    }
}
