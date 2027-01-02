//! The verdict, written in the format the caller asked for.

use crate::core::act;
use crate::core::comment::{self, Page};
use crate::core::finding::Finding;
use crate::core::review::Approval;
use crate::core::sarif::{self, Context, EXIT_COULD_NOT_RUN, RULES_DOC};
use crate::core::shape::Shape;
use crate::core::table;
use crate::faces::check::{Output, Request};
use crate::faces::{Answer, Untracked};
use crate::seams::fs;
use std::path::Path;

pub(super) fn write(
    findings: &[Finding],
    request: &Request,
    root: &Path,
    approval: Option<&Approval>,
    shapes: &[Shape],
) -> String {
    let findings = &act::told_once(findings.to_vec());
    match &request.format {
        Output::Table => table::render(findings),
        Output::Sarif => {
            let mut context = Context::new(&request.version).with_shapes(shapes);
            if fs::exists(&root.join(RULES_DOC)) {
                context = context.with_docs_base(file_uri(root));
            }
            format!("{}\n", sarif::to_json(&sarif::render(findings, &context)))
        }
        // The comment is read on the forge, where a `file:` address to this
        // checkout means nothing, so its rules link to weeder's own repository.
        Output::Markdown { links } => {
            let command = command(request);
            comment::render(findings, &page(request, links, &command, approval, shapes))
        }
    }
}

/// weeder's own repository, where the comment links a rule's section and where
/// a false positive is reported: the manifest's `repository`, its one home.
const HOME: &str = env!("CARGO_PKG_REPOSITORY");

fn page<'a>(
    request: &'a Request,
    links: &'a Option<String>,
    command: &'a str,
    approval: Option<&'a Approval>,
    shapes: &'a [Shape],
) -> Page<'a> {
    Page {
        version: &request.version,
        home: HOME,
        links: links.as_deref(),
        command,
        approval,
        shapes,
    }
}

/// The command that judges what this run judged, the way it judged it, on a
/// person's own machine. What only this machine has, a config path or a
/// message file, stays out of it.
fn command(request: &Request) -> String {
    let mut words = vec!["weeder".to_string(), "check".to_string()];
    if let Some(base) = &request.base {
        words.extend(["--base".to_string(), shell_word(base)]);
    }
    if request.staged {
        words.push("--staged".to_string());
    }
    for scope in &request.scope {
        words.extend(["--scope".to_string(), shell_word(scope)]);
    }
    match request.untracked {
        Some(Untracked::Include) => {
            words.extend(["--untracked".to_string(), "include".to_string()])
        }
        Some(Untracked::Exclude) => {
            words.extend(["--untracked".to_string(), "exclude".to_string()])
        }
        None => {}
    }
    if request.strict {
        words.push("--strict".to_string());
    }
    words.join(" ")
}

/// A word as a shell reads it back: as it is where nothing in it is special to
/// a shell, and in single quotes otherwise.
fn shell_word(word: &str) -> String {
    let plain = !word.is_empty()
        && word
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "-_./:@=+,%".contains(character));
    if plain {
        word.to_string()
    } else {
        format!("'{}'", word.replace('\'', r"'\''"))
    }
}

pub(super) fn could_not_run(request: &Request, reason: &str) -> Answer {
    let context = Context::new(&request.version).could_not_run(reason);
    Answer {
        code: EXIT_COULD_NOT_RUN,
        // A table has nothing to say about a run that never judged anything; the
        // log is the receipt a machine reads, and stderr is what a person reads.
        stdout: match &request.format {
            Output::Sarif => format!("{}\n", sarif::to_json(&sarif::render(&[], &context))),
            Output::Table => String::new(),
            // The comment is what a reviewer reads in place of the log, so a run
            // that judged nothing says so there too, with the reason.
            Output::Markdown { links } => {
                let command = command(request);
                comment::could_not_judge(reason, &page(request, links, &command, None, &[]))
            }
        },
        stderr: vec![reason.to_string()],
    }
}

/// The checkout as a `file:` URI, so `helpUri` resolves against this working
/// tree. A path is written as it is; SARIF wants an absolute URI, and an
/// absolute path is what makes one.
fn file_uri(root: &Path) -> String {
    format!("file://{}", root.display())
}
