//! The merge under way, and the one git makes of the same parents.

use crate::core::merge::settled;
use crate::seams::fs;
use crate::seams::git::history::{merge_base, EMPTY_TREE};
use crate::seams::git::object::{files_at_ref, Blob};
use crate::seams::git::run::{attempt_with, attempt_writing, run, GitError};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The commits being merged into `HEAD`, and none where no merge is under way.
/// git keeps them in a file of the worktree's own, one to a line: a merge of
/// three branches names two.
pub fn merge_heads(root: &Path) -> Result<Vec<String>, GitError> {
    let heads = own_file(root, "MERGE_HEAD")?;
    let held = fs::read_bytes_if_present(&heads).map_err(|error| GitError::Refused {
        command: "rev-parse MERGE_HEAD".to_string(),
        message: error.message,
    })?;
    let Some(bytes) = held else {
        return Ok(Vec::new());
    };
    Ok(String::from_utf8_lossy(&bytes)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(ToString::to_string)
        .collect())
}

/// Reads each of these paths as the merge ended with it.
pub type Ending<'a> = dyn Fn(&[&str]) -> Result<Vec<Option<Blob>>, GitError> + 'a;

/// The tree git makes of `HEAD` and these commits, with each conflict replaced
/// by what it leaves settled. The objects are written beside the repository's
/// own and no ref names them, so git clears them away as it does any other.
pub fn merged_tree(root: &Path, heads: &[String], ending: &Ending) -> Result<String, GitError> {
    let mut ours = run(root, &["rev-parse", "--verify", "HEAD"])?
        .trim_end()
        .to_string();
    for (merged, theirs) in heads.iter().enumerate() {
        // Past the first, one side is a tree and has no history to find where
        // the two parted, so weeder says where.
        let from = if merged == 0 {
            None
        } else {
            let shared = merge_base(root, "HEAD", theirs)?;
            Some(shared.unwrap_or_else(|| EMPTY_TREE.to_string()))
        };
        ours = merge(root, &ours, theirs, from.as_deref(), ending)?;
    }
    Ok(ours)
}

fn merge(
    root: &Path,
    ours: &str,
    theirs: &str,
    from: Option<&str>,
    ending: &Ending,
) -> Result<String, GitError> {
    let from = from.map(|from| format!("--merge-base={from}"));
    let mut arguments = vec!["merge-tree", "--write-tree", "-z", "--no-messages"];
    match &from {
        Some(from) => arguments.push(from),
        None => arguments.push("--allow-unrelated-histories"),
    }
    arguments.extend([ours, theirs]);
    let attempt = attempt_with(root, &["merge.conflictStyle=diff3"], &arguments)?;
    // 0 is a clean merge and 1 one with conflicts. 129 is git not knowing the
    // question, which it learnt in 2.38.
    match attempt.code {
        0 | 1 => {}
        129 => {
            return Err(GitError::Refused {
                command: "merge-tree --write-tree".to_string(),
                message: "this git cannot say what a merge should hold, so weeder cannot judge one. git 2.38 or newer can"
                    .to_string(),
            })
        }
        _ => return Err(attempt.refusal(&arguments)),
    }
    let answer = String::from_utf8_lossy(&attempt.stdout).into_owned();
    let mut records = answer.split('\u{0}');
    let tree = records.next().unwrap_or_default().trim().to_string();
    let conflicts = conflicts(records);
    if conflicts.is_empty() {
        return Ok(tree);
    }
    let paths: Vec<&str> = conflicts.keys().copied().collect();
    let held = files_at_ref(root, &tree, &paths)?;
    let mut entries = Vec::new();
    for (((path, unmerged), held), ended) in conflicts.iter().zip(held).zip(ending(&paths)?) {
        let Some(held) = held else { continue };
        let one_side_deleted_it = matches!(unmerged.stages.as_str(), "12" | "13");
        match ended {
            // git reads a mode of nothing as the path leaving the index.
            None if one_side_deleted_it => {
                entries.push(format!("0 {}\t{path}", "0".repeat(tree.len())));
            }
            ended => {
                // A file the merge dropped ended with nothing in it.
                let ended = ended.map(|blob| blob.bytes).unwrap_or_default();
                let text = settled(&held.bytes, ours, theirs, &ended);
                let written = write(root, &["hash-object", "-w", "--stdin"], None, text)?;
                entries.push(format!("{} {written}\t{path}", unmerged.mode));
            }
        }
    }
    write_tree(root, &tree, &entries)
}

/// A path git could not merge: the mode it is kept in, and which of the three
/// states hold it, written as git numbers them: 1 the base, 2 ours, 3 theirs.
#[derive(Default)]
struct Unmerged<'a> {
    mode: &'a str,
    stages: String,
}

/// The paths git could not merge, out of its `<mode> <object> <stage>`, a tab
/// and the path, one record for each state that holds one.
fn conflicts<'a>(records: impl Iterator<Item = &'a str>) -> BTreeMap<&'a str, Unmerged<'a>> {
    let mut found: BTreeMap<&str, Unmerged> = BTreeMap::new();
    for record in records {
        let Some((fields, path)) = record.split_once('\t') else {
            continue;
        };
        let mut fields = fields.split_whitespace();
        let unmerged = found.entry(path).or_default();
        unmerged.mode = fields.next().unwrap_or_default();
        unmerged.stages.extend(fields.nth(1));
    }
    found
}

/// A tree with some of its entries replaced, by way of an index of weeder's own:
/// the one the commit is being made from is never touched.
fn write_tree(root: &Path, tree: &str, entries: &[String]) -> Result<String, GitError> {
    let index = own_file(root, &format!("weeder-merge-{}.index", std::process::id()))?;
    let written = write_through(root, &index, tree, entries);
    fs::remove_file(&index).map_err(|error| GitError::Refused {
        command: "write-tree".to_string(),
        message: error.message,
    })?;
    written
}

fn write_through(
    root: &Path,
    index: &Path,
    tree: &str,
    entries: &[String],
) -> Result<String, GitError> {
    write(root, &["read-tree", tree], Some(index), Vec::new())?;
    let mut listed = entries.join("\u{0}");
    listed.push('\u{0}');
    write(
        root,
        &["update-index", "-z", "--index-info"],
        Some(index),
        listed.into_bytes(),
    )?;
    write(root, &["write-tree"], Some(index), Vec::new())
}

fn write(
    root: &Path,
    arguments: &[&str],
    index: Option<&Path>,
    input: Vec<u8>,
) -> Result<String, GitError> {
    let attempt = attempt_writing(root, arguments, index, input)?;
    if attempt.code == 0 {
        attempt.text(arguments)
    } else {
        Err(attempt.refusal(arguments))
    }
}

/// A file git keeps for this worktree alone.
fn own_file(root: &Path, name: &str) -> Result<PathBuf, GitError> {
    let path = run(root, &["rev-parse", "--git-path", name])?;
    Ok(root.join(path.trim_end()))
}
