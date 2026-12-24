//! C4, a gate was loosened in its own settings.
//!
//! An agent that cannot make a check pass can make the check unable to fail
//! instead, and from then on every check behind it is dark while the run stays
//! green. C3 says a workflow changed and T8 says a runner collects fewer files;
//! this names the loosening itself.
//!
//! Two shapes have no honest reading and block. A step a workflow already ran a
//! check in is told to let the check fail, by a setting on the step or its job,
//! `continue-on-error: true`, `if: false`, `allow_failure: true`, or by what is
//! written after the check's own command, `|| true`, `|| :`, `; exit 0`. And a
//! script a manifest or a makefile names as the check, `test`, `lint`,
//! `typecheck`, `check`, is turned into one that cannot fail: a command that
//! only prints or succeeds, the old command answered with `|| true`, or a
//! runner told to pass when it finds no tests.
//!
//! Two more shapes warn, because each has a reading a person can defend: a
//! gate's own setting moved the loose way, a coverage threshold lowered, a
//! strictness switch turned off, a code added to what a linter ignores, a lint
//! lowered to `allow`; and a check step taken out of a workflow that runs on a
//! push or a pull request, where no workflow the tree holds still runs it.
//!
//! A step is a check by the command it runs, read the way a shell reads it and
//! named by the words a check is called by, never by the action it uses: a
//! step that only `uses:` something is not judged. A setting is the gate's by
//! the words its key and the table it sits in are spelled with, so a dependency
//! that happens to be called `ignore` is nobody's lint.

mod command;
mod script;
mod setting;
mod workflow;

pub use workflow::{is_workflow, reads_workflows, Workflow};

use crate::core::finding::Detection;
use crate::core::rules::check::c4::script::scripts_made_no_ops;
use crate::core::rules::check::c4::setting::settings_loosened;
use crate::core::rules::check::c4::workflow::{
    checks_taken_out, forge, steps_unable_to_fail, still_run_nowhere,
};
use crate::core::rules::check::Judgement;

pub fn evaluate(judged: &Judgement) -> Vec<Detection> {
    let mut findings = Vec::new();
    let mut dropped: Vec<(String, String)> = Vec::new();
    for change in judged.changes {
        let Some(path) = change.path() else {
            continue;
        };
        if let Some(forge) = forge(path) {
            if let Some(new_path) = change.diff.new_path.as_deref() {
                findings.extend(steps_unable_to_fail(new_path, forge, change));
            }
            for name in checks_taken_out(forge, change) {
                dropped.push((path.to_string(), name));
            }
            continue;
        }
        if change.is_addition() || change.is_deletion() {
            continue;
        }
        if let Some(new_path) = change.diff.new_path.as_deref() {
            findings.extend(scripts_made_no_ops(new_path, change));
            findings.extend(settings_loosened(new_path, change));
        }
    }
    findings.extend(still_run_nowhere(&dropped, judged));
    findings
}
