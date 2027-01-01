//! A cited path, answered by the tree: the one place it names, the several it
//! might, or none.

use crate::core::finding::Stamp;
use crate::core::rules::scan::r1::citation::split_place;
use crate::core::rules::scan::r1::{outside, Complaint};
use crate::core::tree::{Tree, TreeFile};
use std::collections::BTreeSet;

/// What the tree says about a cited path.
pub(super) enum Place<'a> {
    /// The tree answers for it, and this is what it answered with.
    Found(Anchor<'a>),
    /// The tree holds nothing there, and here is why that matters.
    Gone(Complaint),
    /// The citation is the tail of several tracked paths, and these are they.
    Ambiguous(Vec<String>),
    /// Not a citation this rule resolves: a shape prose writes as often as
    /// code does.
    Prose,
}

/// A place a document named, and everything that place holds. This is what a
/// name written beside it is answered by.
#[derive(Debug, Clone)]
pub(super) struct Anchor<'a> {
    /// The files the citation reaches: the one it names, or every file under
    /// the directory it names.
    pub(super) files: Vec<&'a TreeFile>,
    /// Whether it named a directory. That is a wider claim than a file, and the
    /// finding says so rather than pretending the document named one file.
    pub(super) directory: bool,
    /// The place as the finding should name it.
    pub(super) display: String,
}

/// Whether a cited path is still there, and what it points at when it is.
///
/// A brace pattern spells several places at once, `fake-{claude,codex}.sh`, and
/// it is answered by every place it spells: it resolves when each of them does,
/// and what it is reported for is the ones that do not.
pub(super) fn place<'a>(
    tree: &'a Tree,
    document: &str,
    cited: &str,
    extensions: &BTreeSet<String>,
    external: &[String],
) -> Place<'a> {
    let (written, _) = split_place(cited);
    let Some(spelled) = braced(written) else {
        return one_place(tree, document, cited, written, extensions, external);
    };
    let Some(spelled) = spelled else {
        return Place::Prose;
    };
    let mut files: Vec<&TreeFile> = Vec::new();
    let mut directory = false;
    let mut missing = Vec::new();
    let mut ambiguous = Vec::new();
    let mut prose = false;
    for expansion in &spelled {
        match one_place(tree, document, expansion, expansion, extensions, external) {
            Place::Found(anchor) => {
                directory |= anchor.directory;
                for file in anchor.files {
                    if !files.iter().any(|held| held.path == file.path) {
                        files.push(file);
                    }
                }
            }
            Place::Gone(_) => missing.push(format!("`{expansion}`")),
            Place::Ambiguous(paths) => ambiguous.extend(paths),
            Place::Prose => prose = true,
        }
    }
    if !missing.is_empty() {
        return Place::Gone(Complaint {
            stamp: Stamp::Rule,
            what: format!(
                "the docs cite `{cited}`, and the tree holds nothing at {}.",
                missing.join(", ")
            ),
            why: "a pattern names every place it spells, and a reader following it finds some of them gone.".to_string(),
            next: "take the missing names out of the braces, or cite where they are now.".to_string(),
        });
    }
    if !ambiguous.is_empty() {
        ambiguous.sort();
        ambiguous.dedup();
        return Place::Ambiguous(ambiguous);
    }
    if prose {
        return Place::Prose;
    }
    Place::Found(Anchor {
        files,
        directory,
        display: written.to_string(),
    })
}

/// One place a citation names, as [`place`] reads it once the braces are gone.
///
/// A citation that ends in a file extension names a file, and it is resolved
/// wherever it points: a file that moved is the thing this rule exists to
/// report. A citation that ends in a directory name is far weaker, prose is
/// full of `and/or`, of branch names and of another tool's directories, so one
/// of those is resolved only when its first segment is something this tree has.
/// A path with a glob in it resolves on the directory it starts from, because
/// weeder matches globs against paths and a pattern that matches nothing today may
/// be the point of the sentence.
///
/// A document is often written from inside a source root, `adapters/tmux.ts`
/// for `src/adapters/tmux.ts`, so a path the root does not hold is asked of the
/// tails of every tracked path, whole components only. One path ending that way
/// is the place it means; several are reported by name, because a reader cannot
/// tell which one the doc meant and neither can weeder.
///
/// A place the repository listed in `[docs] external` is outside the tree on
/// purpose, and the tree is not asked about it at all. A place `[scope]
/// exclude` set aside is in the repository and unread: it is there, and it
/// pins nothing, because no rule read what it holds.
fn one_place<'a>(
    tree: &'a Tree,
    document: &str,
    cited: &str,
    written: &str,
    extensions: &BTreeSet<String>,
    external: &[String],
) -> Place<'a> {
    let trimmed = written.trim_end_matches('/');
    let file_name = trimmed.rsplit('/').next().unwrap_or(trimmed);
    if outside(external, &[trimmed, file_name]) || tree.sets_aside(trimmed) {
        return Place::Prose;
    }
    if written.starts_with("./") || written.starts_with("../") {
        return from_document(tree, document, cited, trimmed);
    }
    if let Some(prefix) = literal_prefix(trimmed) {
        if prefix.is_empty() || !about_this_tree(tree, &prefix) || tree.sets_aside(&prefix) {
            return Place::Prose;
        }
        if tree.holds_under(&prefix) {
            return Place::Found(under(tree, &prefix, &prefix));
        }
        return Place::Gone(Complaint {
            stamp: Stamp::Rule,
            what: format!("the docs cite `{cited}`, and nothing in the tree is under `{prefix}`."),
            why: "a pattern rooted at a directory that is gone matches nothing, so whoever follows the doc finds an empty answer rather than an error.".to_string(),
            next: format!("point it at the directory `{prefix}` became, or drop the sentence."),
        });
    }
    // The slash a document ends a directory with is part of how it named the
    // place, so what carries one is read as a place and never as a bare name.
    if written.contains('/') {
        if let Some(file) = tree.files.iter().find(|file| file.path == trimmed) {
            return Place::Found(Anchor {
                files: vec![file],
                directory: false,
                display: file.path.clone(),
            });
        }
        if tree.holds_under(trimmed) {
            return Place::Found(under(tree, trimmed, written));
        }
        let named_file = extension_of(trimmed).is_some();
        let ending = tails(tree, trimmed, written.ends_with('/'));
        match &ending[..] {
            [only] => {
                return Place::Found(match tree.files.iter().find(|file| &file.path == only) {
                    Some(file) => Anchor {
                        files: vec![file],
                        directory: false,
                        display: file.path.clone(),
                    },
                    None => under(tree, only, only),
                });
            }
            [] => {}
            _ if named_file || about_this_tree(tree, trimmed) => {
                return Place::Ambiguous(ending);
            }
            _ => return Place::Prose,
        }
        if !named_file && !about_this_tree(tree, trimmed) {
            return Place::Prose;
        }
        return Place::Gone(nothing_there(cited));
    }
    // A bare name with an extension the repository writes files in is a file,
    // wherever it sits.
    let extension = trimmed
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase());
    if !extension.is_some_and(|extension| extensions.contains(&extension)) {
        return Place::Prose;
    }
    let carried: Vec<&TreeFile> = tree
        .files
        .iter()
        .filter(|file| file.name() == trimmed)
        .collect();
    if !carried.is_empty() {
        return Place::Found(Anchor {
            files: carried,
            directory: false,
            display: trimmed.to_string(),
        });
    }
    Place::Gone(Complaint {
        stamp: Stamp::Rule,
        what: format!("the docs cite the file `{cited}`, and no file in the tree carries that name."),
        why: "a reader looking for the file finds none, and the doc describes a repository that no longer exists.".to_string(),
        next: "cite the file the repository has, or delete the reference.".to_string(),
    })
}

/// What R1 says of a cited path no reading of it finds.
fn nothing_there(cited: &str) -> Complaint {
    Complaint {
        stamp: Stamp::Rule,
        what: format!("the docs cite the path `{cited}`, and the tree holds nothing there."),
        why: "a reader following the path finds nothing, and a tool given it fails on a file that has moved or gone.".to_string(),
        next: "cite where the file is now, or delete the reference.".to_string(),
    }
}

/// A path that starts with `./` or `../`, read from the directory of the
/// document that writes it, the way a link is (#224). `./` is asked of the root
/// as well, because `./scripts/run.sh` is how a command is run from there. One
/// that climbs out of the repository names nothing this tree answers for, and
/// one with a glob in it, or that ends in no file's extension, is left to the
/// prose where nothing answers.
fn from_document<'a>(tree: &'a Tree, document: &str, cited: &str, written: &str) -> Place<'a> {
    let readings = [
        joined(document, written),
        written.strip_prefix("./").map(ToString::to_string),
    ];
    let readings: Vec<String> = readings.into_iter().flatten().collect();
    for path in readings.iter().filter(|path| !path.is_empty()) {
        if tree.sets_aside(path) {
            return Place::Prose;
        }
        if let Some(file) = tree.files.iter().find(|file| file.path == *path) {
            return Place::Found(Anchor {
                files: vec![file],
                directory: false,
                display: file.path.clone(),
            });
        }
        if tree.holds_under(path) {
            return Place::Found(under(tree, path, path));
        }
    }
    let names_a_file = extension_of(written).is_some() && literal_prefix(written).is_none();
    if readings.is_empty() || !names_a_file {
        return Place::Prose;
    }
    Place::Gone(nothing_there(cited))
}

/// Every tracked place a path is the tail of, matched on whole components: the
/// files whose path ends in it, unless the document wrote a directory, and the
/// directories whose path ends in it. Sorted, and each named once.
fn tails(tree: &Tree, path: &str, directory_only: bool) -> Vec<String> {
    let file_tail = format!("/{path}");
    let directory_tail = format!("/{path}/");
    let mut places = BTreeSet::new();
    for file in &tree.files {
        if !directory_only && file.path.ends_with(&file_tail) {
            places.insert(file.path.clone());
        }
        for (at, _) in file.path.match_indices(&directory_tail) {
            places.insert(file.path[..at + file_tail.len()].to_string());
        }
    }
    places.into_iter().collect()
}

/// The most places one brace pattern is read as. A pattern that spells more
/// than this is describing a shape of name rather than listing the files it
/// means, and is left to the prose it sits in.
const MOST_EXPANSIONS: usize = 64;

/// Every path a brace pattern spells: `None` where the text holds no group of
/// alternatives, `Some(None)` where it spells more than [`MOST_EXPANSIONS`]. A
/// pair of braces with no comma inside is a placeholder, `{id}`, and stays as
/// it is written.
fn braced(pattern: &str) -> Option<Option<Vec<String>>> {
    first_group(pattern)?;
    let mut spelled = Vec::new();
    Some(expand(pattern, &mut spelled).then_some(spelled))
}

/// Expands the first group of alternatives in `pattern` and every group after
/// it, adding each finished path to `spelled` once. `false` as soon as there
/// are more than [`MOST_EXPANSIONS`] of them.
fn expand(pattern: &str, spelled: &mut Vec<String>) -> bool {
    let Some((open, close, alternatives)) = first_group(pattern) else {
        if !spelled.iter().any(|held| held == pattern) {
            spelled.push(pattern.to_string());
        }
        return spelled.len() <= MOST_EXPANSIONS;
    };
    let (head, tail) = (&pattern[..open], &pattern[close + 1..]);
    alternatives
        .iter()
        .all(|alternative| expand(&format!("{head}{alternative}{tail}"), spelled))
}

/// The first `{...}` holding a comma at its own depth: where it opens, where it
/// closes, and the alternatives between. Braces and commas are ascii, so every
/// index here sits on a character boundary.
fn first_group(pattern: &str) -> Option<(usize, usize, Vec<&str>)> {
    let bytes = pattern.as_bytes();
    let mut from = 0;
    while let Some(offset) = bytes[from..].iter().position(|byte| *byte == b'{') {
        let open = from + offset;
        let mut depth = 0_usize;
        let mut cuts = vec![open];
        let mut close = None;
        for (index, byte) in bytes.iter().enumerate().skip(open) {
            match byte {
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(index);
                        break;
                    }
                }
                b',' if depth == 1 => cuts.push(index),
                _ => {}
            }
        }
        let close = close?;
        if cuts.len() > 1 {
            cuts.push(close);
            let alternatives = cuts
                .windows(2)
                .map(|pair| &pattern[pair[0] + 1..pair[1]])
                .collect();
            return Some((open, close, alternatives));
        }
        from = open + 1;
    }
    None
}

/// What R1 says about a citation that is the tail of several tracked paths.
pub(super) fn ambiguity(cited: &str, paths: &[String]) -> Complaint {
    let named: Vec<String> = paths.iter().map(|path| format!("`{path}`")).collect();
    Complaint {
        stamp: Stamp::Rule,
        what: format!(
            "the docs cite the path `{cited}`, and {} tracked paths end that way: {}.",
            paths.len(),
            named.join(", ")
        ),
        why: "a reader cannot tell which one the doc means, and a tool given the path opens whichever it finds first.".to_string(),
        next: "cite the one it means from the root of the repository.".to_string(),
    }
}

/// Everything the tree holds under a directory, as the place a document named.
pub(super) fn under<'a>(tree: &'a Tree, prefix: &str, display: &str) -> Anchor<'a> {
    let root = format!("{}/", prefix.trim_end_matches('/'));
    Anchor {
        files: tree
            .files
            .iter()
            .filter(|file| file.path.starts_with(&root))
            .collect(),
        directory: true,
        display: display.to_string(),
    }
}

/// Whether the place a link points at is there. A link is written relative to
/// the document it sits in and names exactly one place, so it is resolved from
/// that document's directory and never by a bare name wherever it sits. A
/// destination that climbs out of the repository names nothing this tree
/// answers for.
pub(super) fn linked<'a>(tree: &'a Tree, document: &str, destination: &str) -> Place<'a> {
    let Some(path) = joined(document, destination) else {
        return Place::Prose;
    };
    if path.is_empty() {
        return Place::Prose;
    }
    if let Some(file) = tree.files.iter().find(|file| file.path == path) {
        return Place::Found(Anchor {
            files: vec![file],
            directory: false,
            display: file.path.clone(),
        });
    }
    if tree.holds_under(&path) {
        return Place::Found(under(tree, &path, destination));
    }
    Place::Gone(Complaint {
        stamp: Stamp::Rule,
        what: format!("the docs link to `{destination}`, and the tree holds nothing there."),
        why: "a reader who follows the link lands on nothing, and the page still draws it as though it went somewhere.".to_string(),
        next: "point the link at where the file is now, or take the link out.".to_string(),
    })
}

/// A link's destination as a path from the root of the repository, read from
/// the directory of the document that writes it. `None` where it climbs above
/// the root.
fn joined(document: &str, destination: &str) -> Option<String> {
    let mut parts: Vec<&str> = document
        .rsplit_once('/')
        .map(|(directory, _)| directory.split('/').collect())
        .unwrap_or_default();
    for segment in destination.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    Some(parts.join("/"))
}

/// The line a citation into a resolved file names, when the file is not that
/// long. A document pointing at line 479 of a file with 163 lines in it is as
/// wrong as one pointing at a file that is gone, and it is wrong in a way a
/// reader cannot tell from the page.
pub(super) fn line_complaint(anchor: &Anchor, cited: &str) -> Option<Complaint> {
    let (_, lines) = split_place(cited);
    let (_, last) = lines?;
    // A directory has no lines of its own, and a bare name several files answer
    // to gives no one file to count.
    if anchor.directory {
        return None;
    }
    let [file] = anchor.files[..] else {
        return None;
    };
    // A file weeder could read no text out of has no lines to be past the end of.
    let count = file.content.as_ref()?.lines().count() as u32;
    if last <= count {
        return None;
    }
    let path = &file.path;
    Some(Complaint {
        stamp: Stamp::Rule,
        what: format!("the docs cite `{cited}`, and `{path}` is {count} lines long."),
        why: "a citation past the end of a file lands nowhere, and the lines it was written against have moved somewhere this one does not say.".to_string(),
        next: format!("read `{path}` and cite the line the text sits on now, or drop the number."),
    })
}

/// The extension a path's last segment ends in, lowercased. `None` where the
/// segment carries none, and where the only dot opens it, a dotfile and a
/// directory both name a place rather than a file.
fn extension_of(path: &str) -> Option<String> {
    let name = path.rsplit('/').next().unwrap_or(path);
    let (stem, extension) = name.rsplit_once('.')?;
    if stem.is_empty()
        || extension.is_empty()
        || !extension
            .chars()
            .all(|character| character.is_ascii_alphanumeric())
    {
        return None;
    }
    Some(extension.to_ascii_lowercase())
}

/// Whether a path's first segment is something this tree carries, which is what
/// makes it a path into this repository rather than into one the document is
/// describing.
fn about_this_tree(tree: &Tree, path: &str) -> bool {
    let Some(first) = path.split('/').next() else {
        return false;
    };
    !first.is_empty() && (tree.holds(first) || tree.holds_under(first))
}

/// The part of a pattern before its first glob character, cut back to a
/// directory. `None` where the text carries no glob at all.
fn literal_prefix(pattern: &str) -> Option<String> {
    let first = pattern.find(['*', '?', '['])?;
    let literal = &pattern[..first];
    Some(match literal.rsplit_once('/') {
        Some((directory, _)) => directory.to_string(),
        None => String::new(),
    })
}
