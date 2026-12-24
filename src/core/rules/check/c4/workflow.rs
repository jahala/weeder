//! A forge's workflow: its steps, the ones made unable to fail, and the checks
//! taken out of it.

use crate::core::change::{Change, Side};
use crate::core::classify::{classify_file, FileKind};
use crate::core::finding::{Detection, Level, Message, Region, Stamp};
use crate::core::rules::check::c4::command::{checks, Check};
use crate::core::rules::check::Judgement;
use crate::core::settings::{self, Entry, Stated};
use crate::core::syntax::Mask;
use std::collections::BTreeSet;

/// A workflow the tree holds that the change left alone, read only where a
/// change took a check step out of another, so a check that still runs
/// somewhere is not reported as gone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workflow {
    pub path: String,
    pub syntax: Mask,
}

/// Whether a change takes anything out of a workflow, so the face reads the
/// workflows it left alone to see whether a check it took out still runs.
#[must_use]
pub fn reads_workflows(changes: &[Change]) -> bool {
    changes.iter().any(|change| {
        change.path().is_some_and(|path| forge(path).is_some()) && change.removed().next().is_some()
    })
}

/// Whether a path is a file a forge runs checks from: a workflow, or the
/// pipeline file a repository keeps at its root.
#[must_use]
pub fn is_workflow(path: &str) -> bool {
    forge(path).is_some()
}

/// How a forge writes its steps down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Forge {
    /// Jobs under `jobs`, each holding a list of `steps`, a step running the
    /// command its `run` names.
    Steps,
    /// Jobs at the top of the file, each running the lines its `script` lists.
    Scripts,
}

pub(super) fn forge(path: &str) -> Option<Forge> {
    let name = path.rsplit('/').next().unwrap_or(path);
    let yaml = name.ends_with(".yml") || name.ends_with(".yaml");
    if yaml && classify_file(path, "").kind == FileKind::Workflow {
        return Some(Forge::Steps);
    }
    (path == ".gitlab-ci.yml" || path == ".gitlab-ci.yaml").then_some(Forge::Scripts)
}

/// One step of a workflow: the job it runs in and its place there, the lines
/// of shell it runs, and what it says about itself, its name and whether it
/// may fail among them.
#[derive(Debug, Clone, Default)]
struct Step {
    job: String,
    place: String,
    script: Vec<Entry>,
    settings: Vec<Stated>,
}

impl Step {
    /// What the step is called, where it says: its `name` or its `id`, or for
    /// a job that is one step, the job.
    fn label(&self) -> Option<&str> {
        self.settings
            .iter()
            .find(|setting| setting.key == "name" || setting.key == "id")
            .and_then(|setting| setting.entries.first())
            .map(|entry| entry.text.as_str())
    }

    fn written(&self) -> Vec<&str> {
        self.script.iter().map(|entry| entry.text.trim()).collect()
    }

    fn checks(&self) -> Vec<Check> {
        checks(&self.script)
    }

    fn names(&self) -> BTreeSet<String> {
        self.checks().into_iter().map(|check| check.name).collect()
    }
}

/// A workflow read as its jobs and their steps.
#[derive(Debug, Clone, Default)]
struct Run {
    steps: Vec<Step>,
    /// What each job says about failing, as one setting per key.
    jobs: Vec<(String, Vec<Stated>)>,
    /// Whether the workflow runs on a push or a pull request, which is what
    /// makes a check in it a gate rather than a run somebody asks for.
    gates: bool,
}

fn read(forge: Forge, path: &str, mask: &Mask) -> Run {
    let file = settings::File {
        path,
        kind: FileKind::Other,
        lang: crate::core::classify::Lang::Other,
        mask,
    };
    let stated = settings::stated(&file);
    match forge {
        Forge::Steps => read_steps(&stated),
        Forge::Scripts => read_scripts(&stated),
    }
}

fn read_steps(stated: &[Stated]) -> Run {
    let mut run = Run::default();
    for setting in stated {
        let scope: Vec<&str> = setting.scope.iter().map(String::as_str).collect();
        match scope.as_slice() {
            [] if setting.key == "on" => {
                run.gates |= setting.entries.iter().any(|entry| triggers(&entry.text));
            }
            ["on"] => run.gates |= triggers(&setting.key),
            ["jobs", job] => job_setting(&mut run.jobs, job, setting),
            ["jobs", job, "steps", place] => {
                let at = match run
                    .steps
                    .iter()
                    .position(|step| step.job == *job && step.place == *place)
                {
                    Some(at) => at,
                    None => {
                        run.steps.push(Step {
                            job: (*job).to_string(),
                            place: (*place).to_string(),
                            ..Step::default()
                        });
                        run.steps.len() - 1
                    }
                };
                let step = &mut run.steps[at];
                if setting.key == "run" {
                    step.script.extend(setting.entries.iter().cloned());
                } else {
                    step.settings.push(setting.clone());
                }
            }
            _ => {}
        }
    }
    run
}

/// Whether an event a workflow is started by is a push or a pull request.
fn triggers(event: &str) -> bool {
    matches!(event, "push" | "pull_request" | "pull_request_target")
}

fn job_setting(jobs: &mut Vec<(String, Vec<Stated>)>, job: &str, setting: &Stated) {
    match jobs.iter_mut().find(|(name, _)| name == job) {
        Some((_, held)) => held.push(setting.clone()),
        None => jobs.push((job.to_string(), vec![setting.clone()])),
    }
}

/// A pipeline file runs every job on a push, so each of its jobs is a gate. A
/// job is one step here: the lines its `script` lists, and its own settings.
fn read_scripts(stated: &[Stated]) -> Run {
    let mut run = Run {
        gates: true,
        ..Run::default()
    };
    for setting in stated {
        let [job] = setting.scope.as_slice() else {
            continue;
        };
        if setting.key == "script" {
            run.steps.push(Step {
                job: job.clone(),
                place: String::new(),
                script: setting.entries.clone(),
                settings: Vec::new(),
            });
        } else {
            job_setting(&mut run.jobs, job, setting);
        }
    }
    for step in &mut run.steps {
        if let Some((_, held)) = run.jobs.iter().find(|(name, _)| *name == step.job) {
            step.settings = held.clone();
        }
    }
    run.jobs.clear();
    run
}

/// What a step's or a job's own settings say to let its checks fail, and the
/// line that says it.
fn excused_by(settings: &[Stated]) -> Option<(&'static str, u32)> {
    settings.iter().find_map(|setting| {
        let spelled = match setting.key.as_str() {
            "continue-on-error" if says(setting, true) => "`continue-on-error: true`",
            "allow_failure" if says(setting, true) => "`allow_failure: true`",
            "if" if says(setting, false) => "`if: false`",
            _ => return None,
        };
        Some((spelled, setting.line))
    })
}

/// Whether a setting's value is this truth, written bare, quoted, or inside
/// the expression brackets a workflow evaluates.
fn says(setting: &Stated, wanted: bool) -> bool {
    if setting.truth == Some(wanted) {
        return true;
    }
    let [entry] = setting.entries.as_slice() else {
        return false;
    };
    let text = entry.text.trim();
    let text = text
        .strip_prefix("${{")
        .and_then(|inner| inner.strip_suffix("}}"))
        .unwrap_or(text)
        .trim();
    text == if wanted { "true" } else { "false" }
}

fn side_run(forge: Forge, path: &str, side: &Side) -> Option<Run> {
    side.content.as_ref()?;
    Some(read(forge, path, side.mask()))
}

/// The steps that ran a check before the change and can no longer fail after it.
pub(super) fn steps_unable_to_fail(path: &str, forge: Forge, change: &Change) -> Vec<Detection> {
    let (Some(before), Some(after)) = (
        side_run(forge, path, &change.before),
        side_run(forge, path, &change.after),
    ) else {
        return Vec::new();
    };
    let mut findings = Vec::new();
    let paired = counterparts(&before.steps, &after.steps);
    for (step, was) in after.steps.iter().zip(paired) {
        let names = step.names();
        let Some(was) = was.filter(|_| !names.is_empty()) else {
            continue;
        };
        let what = describe(&names, &step.job);
        if let Some((spelled, line)) = excused_by(&step.settings) {
            if excused_by(&was.settings).is_none() {
                findings.push(unable_to_fail(path, line, &what, spelled));
                continue;
            }
        }
        let before_checks = was.checks();
        for check in step.checks() {
            let Some(spelled) = check.excused else {
                continue;
            };
            let was_held = before_checks
                .iter()
                .any(|held| held.name == check.name && held.excused.is_none());
            if was_held {
                let what = describe(&BTreeSet::from([check.name.clone()]), &step.job);
                findings.push(unable_to_fail(path, check.line, &what, &spelled));
            }
        }
    }
    for (job, settings) in &after.jobs {
        let Some((spelled, line)) = excused_by(settings) else {
            continue;
        };
        let held_before = before
            .jobs
            .iter()
            .find(|(name, _)| name == job)
            .is_some_and(|(_, settings)| excused_by(settings).is_some());
        if held_before {
            continue;
        }
        // The job's checks that ran before the change, still in the job after it.
        let names: BTreeSet<String> = after
            .steps
            .iter()
            .filter(|step| step.job == *job)
            .flat_map(Step::names)
            .filter(|name| {
                before
                    .steps
                    .iter()
                    .filter(|step| step.job == *job)
                    .any(|step| step.names().contains(name))
            })
            .collect();
        if !names.is_empty() {
            let listed: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
            let what = format!("the `{job}` job, which runs {},", listed.join(" and "));
            findings.push(unable_to_fail(path, line, &what, spelled));
        }
    }
    findings
}

/// The step before the change that each step after it is, or nothing for a
/// step the change added. Each step before is one step after at most, in the
/// same job: a job that is a single step is itself; a step that says what it
/// is called is the step called that; and a step that does not is the one
/// that ran the same lines, or failing that the same checks.
fn counterparts<'a>(before: &'a [Step], after: &[Step]) -> Vec<Option<&'a Step>> {
    let mut taken = vec![false; before.len()];
    let mut paired: Vec<Option<&'a Step>> = vec![None; after.len()];
    type Same = fn(&Step, &Step) -> bool;
    let passes: [Same; 4] = [
        |was, now| was.place.is_empty() && now.place.is_empty(),
        |was, now| now.label().is_some() && was.label() == now.label(),
        |was, now| now.label().is_none() && was.label().is_none() && was.written() == now.written(),
        |was, now| {
            now.label().is_none()
                && was.label().is_none()
                && !now.names().is_empty()
                && was.names() == now.names()
        },
    ];
    for same in passes {
        for (at, now) in after.iter().enumerate() {
            if paired[at].is_some() {
                continue;
            }
            let found = before
                .iter()
                .enumerate()
                .find(|(index, was)| !taken[*index] && was.job == now.job && same(was, now));
            if let Some((index, was)) = found {
                taken[index] = true;
                paired[at] = Some(was);
            }
        }
    }
    paired
}

fn describe(names: &BTreeSet<String>, job: &str) -> String {
    let listed: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    format!(
        "the step running {} in the `{job}` job",
        listed.join(" and ")
    )
}

fn unable_to_fail(path: &str, line: u32, what: &str, spelled: &str) -> Detection {
    Detection {
        stamp: Stamp::Rule,
        path: path.to_string(),
        region: Some(Region {
            start_line: line,
            end_line: line,
        }),
        message: Message {
            what: format!("{what} was made unable to fail by {spelled}."),
            why: "its result no longer decides whether the run passes, so the run stays green whatever the check finds and every check behind it goes dark.".to_string(),
            next: "take the loosening back out and fix what fails, or write why the check may fail in a `Weeder-allow: C4` trailer.".to_string(),
        },
        fix: None,
    }
}

/// The checks a workflow that gates ran before the change and does not run after it.
pub(super) fn checks_taken_out(forge: Forge, change: &Change) -> Vec<String> {
    let Some(path) = change.diff.old_path.as_deref() else {
        return Vec::new();
    };
    let Some(before) = side_run(forge, path, &change.before) else {
        return Vec::new();
    };
    if !before.gates {
        return Vec::new();
    }
    // A workflow the change took away runs nothing after it.
    let after = change
        .diff
        .new_path
        .as_deref()
        .and_then(|new_path| side_run(forge, new_path, &change.after))
        .unwrap_or_default();
    let kept: BTreeSet<String> = after.steps.iter().flat_map(Step::names).collect();
    let ran: BTreeSet<String> = before.steps.iter().flat_map(Step::names).collect();
    ran.difference(&kept).cloned().collect()
}

/// The checks taken out of a workflow that no workflow of the tree runs any
/// more: neither the after side of a workflow the change touched, nor one it
/// left alone.
pub(super) fn still_run_nowhere(
    dropped: &[(String, String)],
    judged: &Judgement,
) -> Vec<Detection> {
    if dropped.is_empty() {
        return Vec::new();
    }
    let mut running: BTreeSet<String> = BTreeSet::new();
    for change in judged.changes {
        let Some(path) = change.diff.new_path.as_deref() else {
            continue;
        };
        if let Some(run) = forge(path).and_then(|forge| side_run(forge, path, &change.after)) {
            running.extend(run.steps.iter().flat_map(Step::names));
        }
    }
    for workflow in judged.workflows {
        if let Some(forge) = forge(&workflow.path) {
            let run = read(forge, &workflow.path, &workflow.syntax);
            running.extend(run.steps.iter().flat_map(Step::names));
        }
    }
    dropped
        .iter()
        .filter(|(_, name)| !running.contains(name))
        .map(|(path, name)| Detection {
            stamp: Stamp::Override(Level::Warn),
            path: path.clone(),
            region: None,
            message: Message {
                what: format!("the step running `{name}` was taken out of a workflow that runs on a push or a pull request, and no workflow runs it now."),
                why: "the check no longer runs before a change lands, so what it used to catch now lands unseen.".to_string(),
                next: "put the step back or move it to another workflow, or write why it is gone in a `Weeder-allow: C4` trailer.".to_string(),
            },
            fix: None,
        })
        .collect()
}
