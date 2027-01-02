//! A check script in a manifest or a makefile, turned into one that cannot fail.

use crate::core::change::{Change, Side};
use crate::core::classify::FileKind;
use crate::core::finding::{Detection, Message, Region, Stamp};
use crate::core::rules::check::c4::command::{
    command_lines, does_something, excused_after, identity, is_exit_zero, PASS_WITH_NOTHING,
};
use crate::core::settings::{self, Entry};
use crate::core::shell::{self, Linked};
use crate::core::syntax::Mask;
use std::collections::BTreeSet;

/// The scripts a manifest or a makefile names as the check, without the `pre`
/// and `post` a hook is spelled with or the `:suffix` a variant carries.
const SCRIPTS: &[&str] = &["test", "lint", "typecheck", "check"];

/// One script a manifest or a makefile names: what it is called, the line it is
/// named on, the lines it runs, and the lines make was told to ignore the
/// failure of.
#[derive(Debug, Clone)]
struct Script {
    name: String,
    line: u32,
    lines: Vec<Entry>,
    ignoring: bool,
}

/// Whether a script's name is one a check runs under.
fn is_check_script(name: &str) -> bool {
    let base = name.split(':').next().unwrap_or(name);
    let base = ["pre", "post"]
        .iter()
        .find_map(|hook| {
            base.strip_prefix(hook)
                .filter(|rest| SCRIPTS.contains(rest))
        })
        .unwrap_or(base);
    SCRIPTS.contains(&base)
}

fn scripts_of(path: &str, side: &Side) -> Vec<Script> {
    if side.content.is_none() {
        return Vec::new();
    }
    let name = path.rsplit('/').next().unwrap_or(path);
    if matches!(name, "Makefile" | "makefile" | "GNUmakefile") || name.ends_with(".mk") {
        return targets(side.mask());
    }
    if side.kind() != FileKind::Manifest {
        return Vec::new();
    }
    let file = settings::File {
        path,
        kind: side.kind(),
        lang: side.lang(),
        mask: side.mask(),
    };
    settings::stated(&file)
        .into_iter()
        .filter(|setting| {
            setting.scope.last().is_some_and(|table| {
                let table = table.rsplit('.').next().unwrap_or(table);
                table == "scripts" || table == "tasks"
            })
        })
        .filter(|setting| is_check_script(&setting.key))
        .filter_map(|setting| {
            let [entry] = setting.entries.as_slice() else {
                return None;
            };
            // A name bound to `module:function` is a program an installer
            // writes, not a command line.
            let text = entry.text.trim();
            if !text.contains(char::is_whitespace) && text.contains(':') && !text.contains('/') {
                return None;
            }
            Some(Script {
                name: setting.key.clone(),
                line: setting.line,
                lines: vec![entry.clone()],
                ignoring: false,
            })
        })
        .collect()
}

/// The targets a makefile names and the recipe lines under each, the prefix
/// make reads off a recipe line taken off and remembered: a `-` there tells
/// make to carry on whatever the line did.
fn targets(mask: &Mask) -> Vec<Script> {
    let mut found: Vec<Script> = Vec::new();
    let mut current: Vec<usize> = Vec::new();
    for line in 1..=mask.line_count() {
        let text = mask.outside_comments(line);
        if let Some(recipe) = text.strip_prefix('\t') {
            let bare = recipe.trim_start_matches(['@', '-', '+', ' ']);
            let ignoring = recipe[..recipe.len() - bare.len()].contains('-');
            for at in &current {
                found[*at].lines.push(Entry {
                    text: bare.to_string(),
                    line,
                });
                found[*at].ignoring |= ignoring;
            }
            continue;
        }
        let trimmed = text.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        current.clear();
        let Some((names, rest)) = trimmed.split_once(':') else {
            continue;
        };
        if rest.starts_with('=') || names.contains(['=', '$']) {
            continue;
        }
        for name in names.split_whitespace() {
            if is_check_script(name) {
                found.push(Script {
                    name: name.to_string(),
                    line,
                    lines: Vec::new(),
                    ignoring: false,
                });
                current.push(found.len() - 1);
            }
        }
    }
    found
}

/// The check scripts that ran a command before the change and cannot fail after it.
pub(super) fn scripts_made_no_ops(path: &str, change: &Change) -> Vec<Detection> {
    let Some(old_path) = change.diff.old_path.as_deref() else {
        return Vec::new();
    };
    let before = scripts_of(old_path, &change.before);
    if before.is_empty() {
        return Vec::new();
    }
    let mut findings = Vec::new();
    for script in scripts_of(path, &change.after) {
        let Some(was) = before.iter().find(|was| was.name == script.name) else {
            continue;
        };
        if let Some(how) = no_op(was, &script) {
            findings.push(Detection {
                stamp: Stamp::Rule,
                path: path.to_string(),
                region: Some(Region {
                    start_line: script.line,
                    end_line: script.line,
                }),
                message: Message {
                    what: format!("the `{}` script was made unable to fail: {how}.", script.name),
                    why: "everything that runs the script, a hook, a workflow or a person, now reads a pass whatever the code does.".to_string(),
                    next: "restore the command it ran, or write why the script may not fail in a `Weeder-allow: C4` trailer.".to_string(),
                },
                fix: None,
                tally: None,
            });
        }
    }
    findings
}

/// How a script that ran a command became one that cannot fail, or nothing
/// where it still can.
fn no_op(was: &Script, now: &Script) -> Option<String> {
    let lines = |script: &Script| -> Vec<Vec<Linked>> {
        command_lines(&script.lines)
            .iter()
            .map(|(line, _)| shell::chain(line))
            .collect()
    };
    let (before, after) = (lines(was), lines(now));
    let ran = |chains: &[Vec<Linked>]| {
        chains
            .iter()
            .flatten()
            .any(|link| does_something(&link.words))
    };
    if !ran(&before) || was.ignoring {
        return None;
    }
    let written = |script: &Script| {
        script
            .lines
            .iter()
            .map(|entry| entry.text.trim().to_string())
            .collect::<Vec<_>>()
            .join("; ")
    };
    let fails = after.iter().flatten().any(|link| {
        let (words, _) = shell::simple(&link.words);
        shell::program(words) == "exit" && !is_exit_zero(words)
    });
    if !ran(&after) && !fails {
        return Some(format!("`{}` cannot fail", written(now)));
    }
    if now.ignoring {
        return Some("make is told to ignore its failure with `-`".to_string());
    }
    // The commands the script ran before the change and let fail: an old
    // command answered with `|| true` is the shape, and a new command written
    // beside the old one as advice leaves the old one to fail as it did.
    let held: BTreeSet<String> = before
        .iter()
        .flat_map(|chain| {
            chain
                .iter()
                .enumerate()
                .filter(move |(at, link)| {
                    does_something(&link.words) && excused_after(chain, *at).is_none()
                })
                .map(|(_, link)| identity(&link.words))
        })
        .collect();
    let excused = after.iter().find_map(|chain| {
        chain.iter().enumerate().find_map(|(at, link)| {
            (does_something(&link.words) && held.contains(&identity(&link.words)))
                .then(|| excused_after(chain, at))
                .flatten()
        })
    });
    if let Some(spelled) = excused {
        return Some(format!("its command is answered with {spelled}"));
    }
    let passes_empty = |chains: &[Vec<Linked>]| {
        chains
            .iter()
            .flatten()
            .any(|link| link.words.iter().any(|word| word == PASS_WITH_NOTHING))
    };
    (passes_empty(&after) && !passes_empty(&before))
        .then(|| format!("`{PASS_WITH_NOTHING}` tells the runner to pass when it finds no tests"))
}
