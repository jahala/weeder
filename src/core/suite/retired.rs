//! What a change took out of production, so a check that went with it can be
//! told from a check that was dropped.
//!
//! A flag, a field or a function removed from the product takes its assertions
//! along, and nobody lost anything: there is nothing left for them to hold. The
//! claim that a thing is gone has to be hard to make by accident, because it
//! excuses a check, so four things have to be true. The change took out a line
//! that declares the name. No production file still says it, in the change or in
//! the rest of the repository, which the face asks for these names alone. No
//! line the change added to production is that line with another name in the
//! same place, which is a rename and leaves the behaviour standing. And the
//! assertion reaches the name the way a caller does, as a member, a call or a
//! key, or names a definition: a local of the test that happens to share the
//! word is something else.

use std::collections::BTreeSet;

use crate::core::change::{Change, Side};
use crate::core::classify::{FileKind, Lang};
use crate::core::read::DefinitionKind;
use crate::core::suite::claim::Claim;
use crate::core::syntax::{words, Mask, Word};

/// What the production files a change left alone say of the names it took out.
///
/// A name nobody asked about is not known to be gone, so it excuses nothing. A
/// definition is said wherever its name is written. A field is said only where a
/// line reaches for one, because a word like `store` is also what some other
/// file calls a variable of its own.
#[derive(Debug, Default)]
pub struct Elsewhere {
    /// The names the tree was asked about.
    asked: Retired,
    /// The ones it still says.
    said: BTreeSet<String>,
}

impl Elsewhere {
    #[must_use]
    pub fn of(asked: Retired) -> Elsewhere {
        Elsewhere {
            asked,
            said: BTreeSet::new(),
        }
    }

    /// Whether there is nothing left to look for: no name was asked about, or
    /// every one of them has been found.
    #[must_use]
    pub fn is_settled(&self) -> bool {
        self.asked.names().all(|name| self.said.contains(name))
    }

    /// Reads one production file the change left alone.
    pub fn read(&mut self, lang: Lang, content: &str) {
        if !self.asked.names().any(|name| content.contains(name)) {
            return;
        }
        let mask = Mask::of(lang, content);
        for line in 1..=mask.line_count() {
            let text = mask.outside_comments(line);
            for word in words(&text) {
                if self.asked.definitions.contains(word.text)
                    || (self.asked.fields.contains(word.text) && reaches(&text, &word))
                {
                    self.said.insert(word.text.to_string());
                }
            }
        }
    }

    fn is_gone(&self, name: &str) -> bool {
        self.asked.names().any(|asked| asked == name) && !self.said.contains(name)
    }
}

/// The names a change took out of production.
#[derive(Debug, Default)]
pub struct Retired {
    /// Fields and keys, which a check reaches as a member or a key.
    fields: BTreeSet<String>,
    /// Functions, types and constants, which a check may also name bare.
    definitions: BTreeSet<String>,
}

impl Retired {
    pub(crate) fn of(changes: &[Change]) -> Retired {
        let mut found = Retired::default();
        for change in changes.iter().filter(|change| ships(&change.before)) {
            let mask = change.before.mask();
            for (line, _) in change
                .removed()
                .filter(|(line, _)| !in_a_test(&change.before, *line))
            {
                found.fields.extend(declared(mask, line));
            }
            let removed: BTreeSet<u32> = change.removed().map(|(line, _)| line).collect();
            found.definitions.extend(
                change
                    .before
                    .outline
                    .flatten()
                    .into_iter()
                    .filter(|definition| {
                        !matches!(
                            definition.kind,
                            DefinitionKind::Import
                                | DefinitionKind::Export
                                | DefinitionKind::Variable
                                | DefinitionKind::Other
                        )
                    })
                    .filter(|definition| removed.contains(&definition.start_line))
                    .filter(|definition| !in_a_test(&change.before, definition.start_line))
                    .map(|definition| definition.name.clone()),
            );
        }
        if found.fields.is_empty() && found.definitions.is_empty() {
            return found;
        }
        let standing = still_said(changes);
        let written = renamings(changes);
        let gone = |name: &String| !standing.contains(name) && !renamed(changes, name, &written);
        found.fields.retain(gone);
        found.definitions.retain(gone);
        found
    }

    fn names(&self) -> impl Iterator<Item = &str> {
        self.fields
            .iter()
            .chain(&self.definitions)
            .map(String::as_str)
    }

    /// Leaves only the names the rest of the repository says no more either.
    pub(crate) fn gone_from(mut self, elsewhere: &Elsewhere) -> Retired {
        self.fields.retain(|name| elsewhere.is_gone(name));
        self.definitions.retain(|name| elsewhere.is_gone(name));
        self
    }

    /// The retired name a claim is about, where it is about one.
    pub(crate) fn held_by(&self, claim: &Claim) -> Option<String> {
        let bound = claim
            .subjects
            .iter()
            .filter_map(|subject| subject.bound.as_deref());
        std::iter::once(claim.line.as_str())
            .chain(bound)
            .find_map(|text| {
                words(text)
                    .find(|word| {
                        self.definitions.contains(word.text)
                            || (self.fields.contains(word.text)
                                && (word.is_member() || word.is_called() || is_quoted(word)))
                    })
                    .map(|word| word.text.to_string())
            })
    }
}

/// Whether a side is a production file of the product.
fn ships(side: &Side) -> bool {
    side.is(FileKind::Prod)
}

/// Whether a line sits in a test the production file carries.
fn in_a_test(side: &Side, line: u32) -> bool {
    side.tests
        .units
        .iter()
        .any(|unit| unit.start_line <= line && line <= unit.end_line)
}

/// Whether a line reaches for a field by this word: as a member, a call or a
/// key, by handing it on by name, `build(store=False)`, or by taking it out of a
/// value, `const { store } = body`, on a line of its own where the braces are
/// lines apart.
fn reaches(line: &str, word: &Word<'_>) -> bool {
    let inside = |open: char, close: char| {
        let before = &line[..word.start];
        before.matches(open).count() > before.matches(close).count()
    };
    word.is_member()
        || word.is_called()
        || is_quoted(word)
        || inside('{', '}')
        || (inside('(', ')') && word.after == Some('='))
        || line.trim().strip_suffix(',') == Some(word.text)
}

/// Whether a word is the whole of a string: `"store"`.
fn is_quoted(word: &Word<'_>) -> bool {
    matches!((word.before, word.after), (Some(open), Some(close)) if open == close && matches!(open, '"' | '\'' | '`'))
}

/// The field or key a line declares: the last word before the first single
/// `:` of the line, `store: false`, `pub store: bool`, `"store": False`, and
/// the member an assignment sets, `self.store = False`.
fn declared(mask: &Mask, line: u32) -> Option<String> {
    let text = mask.outside_comments(line);
    let word = words(&text).find(|word| {
        let rest = text[word.end..]
            .trim_start_matches(['"', '\'', '`', '?'])
            .trim_start();
        let keyed = rest.starts_with(':') && !rest.starts_with("::") && !rest.starts_with(":=");
        let set = word.is_member() && rest.starts_with('=') && !rest.starts_with("==");
        keyed || set
    })?;
    // A key is what the line opens with, after the words that say who may see
    // it: a `:` further in belongs to an argument, a condition or a slice.
    let opened = text[..word.start]
        .chars()
        .all(|character| character.is_alphanumeric() || " \t_\"'`.".contains(character));
    opened.then(|| word.text.to_string())
}

/// Every word the change leaves in the production files it touched, in code
/// and in strings, outside the tests they carry.
fn still_said(changes: &[Change]) -> BTreeSet<String> {
    let mut said = BTreeSet::new();
    for change in changes.iter().filter(|change| ships(&change.after)) {
        let mask = change.after.mask();
        for line in (1..=mask.line_count()).filter(|line| !in_a_test(&change.after, *line)) {
            said.extend(words(&mask.outside_comments(line)).map(|word| word.text.to_string()));
        }
    }
    said
}

/// The lines the change added to production, each written once for every word
/// in it with that word blanked, so a line that differs by one name is found by
/// looking it up.
fn renamings(changes: &[Change]) -> BTreeSet<String> {
    let mut blanked = BTreeSet::new();
    for change in changes.iter().filter(|change| ships(&change.after)) {
        for (_, text) in change.added() {
            let named: BTreeSet<&str> = words(text).map(|word| word.text).collect();
            blanked.extend(named.into_iter().map(|name| without(text, name)));
        }
    }
    blanked
}

/// Whether a line that said the name came back with another in its place.
fn renamed(changes: &[Change], name: &str, written: &BTreeSet<String>) -> bool {
    changes
        .iter()
        .filter(|change| ships(&change.before))
        .flat_map(Change::removed)
        .filter(|(_, text)| words(text).any(|word| word.text == name))
        .any(|(_, text)| written.contains(&without(text, name)))
}

/// A line without its spacing, with every place it says one name blanked.
fn without(text: &str, name: &str) -> String {
    let mut line = String::new();
    let mut from = 0;
    for word in words(text).filter(|word| word.text == name) {
        line.push_str(&text[from..word.start]);
        line.push('\0');
        from = word.end;
    }
    line.push_str(&text[from..]);
    line.split_whitespace().collect::<Vec<&str>>().join(" ")
}
