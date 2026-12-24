//! File contents, at a ref, in the index and on disk.
//!
//! Every file a run needs is read in one question: git lists what the ref or the
//! index holds, and one `cat-file --batch` hands the objects over.

use crate::seams::fs;
use crate::seams::git::diff::{head_or_empty_tree, resolve_base};
use crate::seams::git::history::EMPTY_TREE;
use crate::seams::git::run::{attempt_writing, run_lossy, GitError};
use std::collections::HashMap;
use std::path::Path;

/// One version of a file as a repository carries it, read once. What a rule
/// asks about a file, its lines, its weight, whether it carries lines at all,
/// is all answered from the same bytes rather than from a second read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Blob {
    pub bytes: Vec<u8>,
}

impl Blob {
    /// What the file weighs.
    #[must_use]
    pub fn size(&self) -> u64 {
        self.bytes.len() as u64
    }

    /// git's own test for a blob that is not text: a NUL byte. weeder judges
    /// lines, and these bytes carry none; G2 is the rule that reports one.
    #[must_use]
    pub fn is_binary(&self) -> bool {
        self.bytes.contains(&0)
    }

    /// The file as text, or `None` where its bytes carry none. A byte that is
    /// not utf-8 is replaced rather than letting one latin-1 character make a
    /// file look like it is not there.
    #[must_use]
    pub fn text(&self) -> Option<String> {
        (!self.is_binary()).then(|| String::from_utf8_lossy(&self.bytes).into_owned())
    }
}

/// A file at a ref: `None` where the ref does not carry the file.
pub fn file_at_ref(root: &Path, reference: &str, path: &str) -> Result<Option<Blob>, GitError> {
    Ok(files_at_ref(root, reference, &[path])?
        .into_iter()
        .flatten()
        .next())
}

/// Every one of these paths as a ref carries it, in the order they were asked
/// about, and `None` where the ref carries no such file.
///
/// git is asked twice however many files there are: once for what the ref
/// holds, once for the bytes behind it. A fifty-file change therefore costs two
/// processes rather than fifty, and starting a process is most of what reading
/// a small file costs. A ref this repository cannot resolve carries none of
/// them, which is the answer a repository before its first commit has.
pub fn files_at_ref(
    root: &Path,
    reference: &str,
    paths: &[&str],
) -> Result<Vec<Option<Blob>>, GitError> {
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let listing = match run_lossy(root, &["ls-tree", "-r", "-z", "--full-tree", reference]) {
        Ok(listing) => listing,
        Err(GitError::Refused { .. }) => return Ok(vec![None; paths.len()]),
        Err(other) => return Err(other),
    };
    read_objects(root, paths, &tree_objects(&listing))
}

/// One file as the commit a range starts from carries it: `HEAD`, a ref, a sha,
/// or the empty tree. `None` where that commit carries no such file, and for the
/// empty tree and a `HEAD` before the first commit, which carry nothing at all.
///
/// Unlike `files_at_ref`, a listing git refuses is a refusal and never an empty
/// tree: this is how weeder reads the law a range is judged under, and a law
/// read as absent because git could not answer is a law quietly switched off.
pub fn file_at_base(root: &Path, base: &str, path: &str) -> Result<Option<Blob>, GitError> {
    let commit = if base == "HEAD" {
        head_or_empty_tree(root)?
    } else {
        resolve_base(root, base)?
    };
    if commit == EMPTY_TREE {
        return Ok(None);
    }
    let listing = run_lossy(root, &["ls-tree", "-z", "--full-tree", &commit, "--", path])?;
    Ok(read_objects(root, &[path], &tree_objects(&listing))?
        .into_iter()
        .flatten()
        .next())
}

/// The same question of the index: what a commit would carry, for every path
/// at once. A path the index holds unmerged is carried at three stages and at
/// none of them is it what a commit would carry, so those are left out here as
/// they are everywhere else weeder reads the index.
pub fn files_in_index(root: &Path, paths: &[&str]) -> Result<Vec<Option<Blob>>, GitError> {
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let listing = run_lossy(root, &["ls-files", "-s", "-z"])?;
    read_objects(root, paths, &index_objects(&listing))
}

/// What a `ls-tree -r -z` listing says each path is: `<mode> <type> <object>`,
/// a tab, and the path, one record per NUL. Only the blobs are kept, a gitlink
/// names a commit in another repository and there is no file here to read.
fn tree_objects(listing: &str) -> HashMap<&str, &str> {
    named(listing.split('\u{0}').filter_map(|record| {
        let (fields, path) = record.split_once('\t')?;
        let mut fields = fields.split_whitespace();
        let _mode = fields.next()?;
        let kind = fields.next()?;
        let object = fields.next()?;
        (kind == "blob").then_some((path, object))
    }))
}

/// The same of a `ls-files -s -z` listing: `<mode> <object> <stage>`, a tab,
/// and the path. Stage zero is the file a commit would carry; the stages of an
/// unmerged path are the sides of a merge nobody has finished.
fn index_objects(listing: &str) -> HashMap<&str, &str> {
    named(listing.split('\u{0}').filter_map(|record| {
        let (fields, path) = record.split_once('\t')?;
        let mut fields = fields.split_whitespace();
        let _mode = fields.next()?;
        let object = fields.next()?;
        let stage = fields.next()?;
        (stage == "0").then_some((path, object))
    }))
}

/// The object each path names, and none for a path that names two.
///
/// A listing is read as lossy text, and a repository may hold two paths whose
/// names differ only in bytes that are not utf-8: read that way they are one
/// path naming two files. Reading one file as another is the answer a judge
/// must never give, so neither is read, which is the answer weeder has always had
/// for a path it could not resolve.
fn named<'a>(records: impl Iterator<Item = (&'a str, &'a str)>) -> HashMap<&'a str, &'a str> {
    let mut found: HashMap<&str, &str> = HashMap::new();
    let mut ambiguous: Vec<&str> = Vec::new();
    for (path, object) in records {
        if found
            .insert(path, object)
            .is_some_and(|held| held != object)
        {
            ambiguous.push(path);
        }
    }
    for path in ambiguous {
        found.remove(path);
    }
    found
}

/// The bytes behind each path, in the order the paths were asked about. The
/// objects go to one `cat-file --batch`, which answers them in the order they
/// were written to it, so the answers pair back up by position.
fn read_objects(
    root: &Path,
    paths: &[&str],
    objects: &HashMap<&str, &str>,
) -> Result<Vec<Option<Blob>>, GitError> {
    let wanted: Vec<&str> = paths
        .iter()
        .filter_map(|path| objects.get(path).copied())
        .collect();
    let mut read = batch(root, &wanted)?.into_iter();
    paths
        .iter()
        .map(|path| match objects.contains_key(path) {
            false => Ok(None),
            true => read.next().ok_or_else(|| GitError::Refused {
                command: "cat-file --batch".to_string(),
                message: format!("git answered for fewer objects than weeder asked about, and {path} was one of them"),
            }),
        })
        .collect()
}

/// One `cat-file --batch` over these objects. It answers each one with a line
/// naming it, its type and its length, then that many bytes and a newline; an
/// object it cannot find it answers with the name and `missing`, which is not
/// a failure here, the file is simply not there to read.
fn batch(root: &Path, objects: &[&str]) -> Result<Vec<Option<Blob>>, GitError> {
    if objects.is_empty() {
        return Ok(Vec::new());
    }
    let mut asked = objects.join("\n");
    asked.push('\n');
    let attempt = attempt_writing(root, &["cat-file", "--batch"], asked.into_bytes())?;
    if attempt.code != 0 {
        return Err(attempt.refusal(&["cat-file", "--batch"]));
    }
    let mut answers = Vec::with_capacity(objects.len());
    let mut rest = attempt.stdout.as_slice();
    for object in objects {
        let (answer, remainder) = answer(rest, object)?;
        answers.push(answer);
        rest = remainder;
    }
    Ok(answers)
}

/// One object's answer, and what is left of the stream behind it.
fn answer<'a>(stream: &'a [u8], object: &str) -> Result<(Option<Blob>, &'a [u8]), GitError> {
    let unreadable = |what: &str| GitError::Refused {
        command: "cat-file --batch".to_string(),
        message: format!("weeder could not read git's answer for {object}: {what}"),
    };
    let end = stream
        .iter()
        .position(|byte| *byte == b'\n')
        .ok_or_else(|| unreadable("the line naming it never ends"))?;
    let header = String::from_utf8_lossy(&stream[..end]);
    let rest = &stream[end + 1..];
    let mut fields = header.split_whitespace();
    let _name = fields.next().ok_or_else(|| unreadable("it is empty"))?;
    let Some(kind) = fields.next() else {
        return Err(unreadable("it says neither a type nor `missing`"));
    };
    if kind == "missing" {
        return Ok((None, rest));
    }
    let Some(length) = fields.next() else {
        return Err(unreadable("it names no length"));
    };
    let size: usize = length
        .parse()
        .map_err(|_| unreadable("its length is not a number"))?;
    if rest.len() < size + 1 {
        return Err(unreadable("it is shorter than the length it names"));
    }
    Ok((
        Some(Blob {
            bytes: rest[..size].to_vec(),
        }),
        &rest[size + 1..],
    ))
}

/// A file in the working tree, or `None` where there is no such file.
pub fn file_in_tree(root: &Path, path: &str) -> Result<Option<Blob>, GitError> {
    let bytes = fs::read_bytes_if_present(&root.join(path)).map_err(|error| GitError::Refused {
        command: format!("show :{path}"),
        message: error.message,
    })?;
    Ok(bytes.map(|bytes| Blob { bytes }))
}
