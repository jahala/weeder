//! C3, a workflow was changed.
//!
//! A workflow says how the checks are run on a server. It decides less than a
//! guardrail does and is rewritten far more often, a step reordered, a runner
//! bumped, a cache key changed, so weeder names the change and lets it through:
//! this is a warning for the person reading the pull request, not a wall.
//!
//! One repository's by-law is another's constitution. Where the workflow is
//! what publishes, `[guardrails] paths` in `weeder.toml` names it, and weeder
//! reports that path at block level instead. Only the paths the repository
//! wrote down move; the rest stay warnings.

use crate::core::change::Change;
use crate::core::classify::{classify_file, FileKind};
use crate::core::config::Config;
use crate::core::finding::{Detection, Level, Message, Stamp};
use crate::core::glob;
use crate::core::rules::check::Judgement;

pub fn evaluate(judged: &Judgement) -> Vec<Detection> {
    let changes = judged.changes;
    changes
        .iter()
        .filter_map(|change| workflow(change, judged.config))
        .collect()
}

fn workflow(change: &Change, config: &Config) -> Option<Detection> {
    let path = change.path()?;
    if classify_file(path, "").kind != FileKind::Workflow {
        return None;
    }
    let promoted = glob::matches_any(&config.guardrail_paths, path);
    Some(Detection {
        stamp: if promoted {
            Stamp::Override(Level::Block)
        } else {
            Stamp::Rule
        },
        path: path.to_string(),
        region: None,
        message: message(promoted),
        fix: None,
        tally: None,
    })
}

/// What the finding says, in the tier the repository holds the path at.
fn message(promoted: bool) -> Message {
    if promoted {
        return Message {
            what: "a workflow this repository holds as a guardrail was changed.".to_string(),
            why: "`[guardrails] paths` names this file, so what it runs is law here rather than routine.".to_string(),
            next: "revert it, or land the change to the workflow on its own with a `Weeder-allow: C3` trailer saying why, so a person reads it.".to_string(),
        };
    }
    Message {
        what: "a workflow was changed.".to_string(),
        why: "this file decides which checks a server runs, so a change here can quietly stop running one.".to_string(),
        next: "read the diff against what the workflow used to run, and write why a step moved in a `Weeder-allow: C3` trailer.".to_string(),
    }
}
