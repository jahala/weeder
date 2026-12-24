//! A cited command or symbol, answered by the help it prints or by the code that carries it.

use super::declared_names;
use crate::core::finding::{Level, Stamp};
use crate::core::rules::scan::r1::place::Anchor;
use crate::core::rules::scan::r1::{is_document, Complaint};
use crate::core::syntax;
use crate::core::tree::{CommandListing, Tree};
use std::collections::BTreeSet;

/// Every name the repository still carries, outside the prose being judged.
///
/// A symbol resolves against what the code declares, what the code writes, what
/// the code quotes, and what the repository's data holds, a vendored schema, a
/// manifest, the map. A name in a string is one the program still carries, an
/// allowlist of variables, a case label, the shell a template holds, so it
/// answers a citation even though it keeps no export alive. A name in a comment
/// is only mentioned, and a name nothing but prose still mentions is what this
/// rule is for. The documents R1 reads are the one place it does not look: a
/// citation that could vouch for itself, or for the one in the paragraph above
/// it, would never go stale and would never be worth reading.
pub(super) fn known_identifiers(tree: &Tree) -> BTreeSet<String> {
    let mut known = declared_names(tree);
    for file in tree.code() {
        let mask = file.mask();
        for line in 1..=mask.line_count() {
            known.extend(
                syntax::words(&mask.outside_comments(line))
                    .into_iter()
                    .map(|word| word.text.to_string()),
            );
        }
    }
    for file in &tree.files {
        if file.is_code() || is_document(&file.path) {
            continue;
        }
        known.extend(
            syntax::words(file.text())
                .into_iter()
                .map(|word| word.text.to_string()),
        );
    }
    known
}

/// The name a cited symbol is answered by: what follows its last `.` or `::`,
/// without the parentheses of a call.
pub(super) fn symbol_name(cited: &str) -> &str {
    cited
        .trim_end_matches("()")
        .rsplit(['.', ':'])
        .next()
        .unwrap_or(cited)
}

/// Whether a cited command still spells itself that way: every subcommand it
/// walks through, and every flag it passes, against the command's own help.
pub(super) fn command_complaint(tree: &Tree, cited: &str) -> Vec<Complaint> {
    let words: Vec<&str> = cited.split_whitespace().collect();
    let Some(first) = words.first() else {
        return Vec::new();
    };
    let mut path = vec![first.to_string()];
    let Some(mut listing) = tree.listing(&path) else {
        return Vec::new();
    };
    let mut reachable: Vec<&CommandListing> = vec![listing];
    let mut complaints = Vec::new();

    let mut index = 1;
    while let Some(word) = words.get(index) {
        if word.starts_with('-') {
            break;
        }
        let mut deeper = path.clone();
        deeper.push((*word).to_string());
        match tree.listing(&deeper) {
            Some(found) => {
                path = deeper;
                listing = found;
                reachable.push(found);
                index += 1;
            }
            None => {
                // A command that offers subcommands and does not offer this one
                // is being cited as something it is not. A command that offers
                // none at all is being given an argument, which is not weeder's
                // to judge.
                if !listing.subcommands.is_empty() {
                    complaints.push(Complaint {
                        stamp: Stamp::Rule,
                        what: format!("the docs cite `{cited}`, and `{}` has no subcommand `{word}`.", path.join(" ")),
                        why: "the command as written fails the moment anyone runs it, and the doc is the only place it still exists.".to_string(),
                        next: format!("run `{} --help` and cite a subcommand it prints.", path.join(" ")),
                    });
                }
                break;
            }
        }
    }

    let known: BTreeSet<&str> = reachable
        .iter()
        .flat_map(|listing| listing.flags.iter().map(String::as_str))
        .collect();
    for word in &words[index.min(words.len())..] {
        let Some(flag) = spelled_flag(word) else {
            continue;
        };
        if known.contains(flag) {
            continue;
        }
        complaints.push(Complaint {
            stamp: Stamp::Rule,
            what: format!("the docs cite `{cited}`, and `{}` has no flag `{flag}`.", path.join(" ")),
            why: "the command as written is refused the moment anyone runs it, and a reader has no way to tell that from the doc.".to_string(),
            next: format!("run `{} --help` and cite a flag it prints.", path.join(" ")),
        });
    }
    complaints
}

/// The flag a word spells, or `None` where the word is not one: a value that
/// happens to open with a dash, a bare `--`, a negative number.
fn spelled_flag(word: &str) -> Option<&str> {
    let flag = word.split_once('=').map_or(word, |(flag, _)| flag);
    let rest = flag.strip_prefix("--").or_else(|| flag.strip_prefix('-'))?;
    rest.chars()
        .next()
        .is_some_and(char::is_alphabetic)
        .then_some(flag)
}

/// Whether a cited symbol is still anywhere in the code, and how loudly to say
/// that it is not.
///
/// A paragraph that names a place and then a symbol has made one claim, not
/// two: that the place declares the name. weeder asks the place first, the whole
/// repository second, and reports what neither answered at warning level naming
/// the place, because a reader can go and look. A name with no place beside it
/// is a word in a sentence as often as it is a symbol, so it is asked of the
/// repository alone and reported as a note: still there for anyone reading the
/// whole log, and never the loudest thing in it.
pub(super) fn symbol_complaint(
    known: &BTreeSet<String>,
    anchor: Option<&Anchor>,
    cited: &str,
) -> Vec<Complaint> {
    let name = symbol_name(cited);
    if name.is_empty() {
        return Vec::new();
    }
    let Some(anchor) = anchor else {
        if known.contains(name) {
            return Vec::new();
        }
        return vec![Complaint {
            stamp: Stamp::Override(Level::Note),
            what: format!("the docs cite the symbol `{cited}`, and no code declares, uses or quotes `{name}`."),
            why: "a name the program no longer carries sends a reader looking for code that was renamed or deleted.".to_string(),
            next: "cite the name the code carries now, or delete the reference.".to_string(),
        }];
    };
    let declared = anchor
        .files
        .iter()
        .any(|file| file.outline.find(name).is_some());
    if declared || known.contains(name) {
        return Vec::new();
    }
    let place = if anchor.directory {
        format!("the directory `{}`", anchor.display)
    } else {
        format!("the file `{}`", anchor.display)
    };
    vec![Complaint {
        stamp: Stamp::Rule,
        what: format!("the docs cite `{cited}` beside {place}, and neither it nor the rest of the tree declares `{name}`."),
        why: "a name the paragraph pins to a place is a claim about that place, and a reader who goes there finds nothing of the kind.".to_string(),
        next: format!("cite the name {place} carries now, or delete the reference."),
    }]
}
