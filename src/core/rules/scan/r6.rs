//! R6, a text file already holds a control character.
//!
//! G3 judges the change that brings one in and says nothing of a byte the file
//! already held, so an edit beside it is not blamed for it. That leaves the
//! repository that arrived with one: git calls the file binary, every change to
//! it reads `Binary files differ`, and no rule about a change will ever say why.
//! So the tree is read for the same characters.
//!
//! One finding per file and character, at the first line it stands on. What it
//! costs is the file's to pay, whether it holds one or forty, and a recorded
//! terminal session holds one on nearly every line.

use std::collections::BTreeMap;

use crate::core::config::Config;
use crate::core::control::{is_unprintable, point, NUL};
use crate::core::finding::{Detection, Message, Region, Stamp};
use crate::core::tree::{Tree, TreeFile};

/// Where a character stands in a file: the first line, and how many lines.
struct Held {
    first: u32,
    lines: u32,
}

pub fn evaluate(tree: &Tree, _config: &Config) -> Vec<Detection> {
    tree.files.iter().flat_map(unprintable).collect()
}

fn unprintable(file: &TreeFile) -> Vec<Detection> {
    let mut held: BTreeMap<char, Held> = BTreeMap::new();
    for (line, text) in (1..).zip(file.text().lines()) {
        let mut seen: Vec<char> = Vec::new();
        for character in text.chars().filter(|character| is_unprintable(*character)) {
            if seen.contains(&character) {
                continue;
            }
            seen.push(character);
            held.entry(character)
                .or_insert(Held {
                    first: line,
                    lines: 0,
                })
                .lines += 1;
        }
    }
    held.iter()
        .map(|(character, held)| finding(&file.path, *character, held))
        .collect()
}

fn finding(path: &str, character: char, held: &Held) -> Detection {
    let place = match held.lines {
        1 => "on this line".to_string(),
        lines => format!("on {lines} lines, this one first"),
    };
    let why = if character == NUL {
        "git takes the whole file for binary and writes `Binary files differ` in place of every change to it, so no reviewer sees its lines."
    } else {
        "it prints as nothing or moves the cursor, so the line a reviewer reads is not the line the file holds."
    };
    Detection {
        stamp: Stamp::Rule,
        path: path.to_string(),
        region: Some(Region {
            start_line: held.first,
            end_line: held.first,
        }),
        message: Message {
            what: format!(
                "the file holds a control character, {}, {place}.",
                point(character)
            ),
            why: why.to_string(),
            next: "delete it, or write it as the escape the language reads where the program needs the character.".to_string(),
        },
        fix: None,
        tally: None,
    }
}
