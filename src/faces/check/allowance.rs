//! Which allowances travel with the change, and which of them this run honours.

use crate::core::finding::Finding;
use crate::core::review::{self, Approval};
use crate::core::suppress::{
    parse_commit_suppressions, InlineSuppressionError, Suppression, SuppressionSource, MARKER,
};
use crate::faces::check::Request;
use crate::seams::{fs, git};
use std::path::Path;

/// The findings of a `--strict` run, where a suppression is reported and not
/// honoured: the finding keeps the suppression it carries and gets its own level
/// back, so a gate an agent wrote an allowance for still stops it, and the
/// reviewer sees both. A caller that judges a change the message travels with
/// says so, and the one allowance a person could have written there is honoured;
/// `honoured` says which that is and why it is the only one.
pub(super) fn restored(
    mut findings: Vec<Finding>,
    request: &Request,
    approval: Option<&Approval>,
) -> Vec<Finding> {
    for finding in &mut findings {
        if honoured(finding, request, approval) {
            continue;
        }
        if let Some(level) = finding.suppressed.as_ref().and_then(|s| s.original_level) {
            finding.level = level;
        }
    }
    findings
}

/// Whether an allowance this run is honouring is what took the level off this
/// finding. Only a trailer can be one, and only where the caller judges a change
/// the message travels with, or where a person with write access approved the
/// judged commit of a pull request; everything else gets the level its rule carries
/// back, so the reviewer sees the finding and what was said about it both.
fn honoured(finding: &Finding, request: &Request, approval: Option<&Approval>) -> bool {
    (request.honour_trailers || approval.is_some())
        && finding
            .suppressed
            .as_ref()
            .is_some_and(|suppression| suppression.source == SuppressionSource::CommitTrailer)
}

/// The `Weeder-allow:` trailers travelling with the change: the message handed in
/// with `--message-file`, and every commit a judged range carries. git's own
/// COMMIT_EDITMSG is never read: at pre-commit time it still holds the previous
/// commit's message, and a trailer must never outlive the change it was written for.
pub(super) fn trailers(request: &Request, root: &Path) -> Result<Vec<Suppression>, String> {
    let mut messages = Vec::new();
    if let Some(path) = &request.message_file {
        messages.push(fs::read(path).map_err(|error| {
            format!("{error} --message-file must name a file weeder can read.")
        })?);
    }
    if let Some(base) = &request.base {
        let tip = request.tip.as_deref().unwrap_or("HEAD");
        messages.extend(
            git::commit_messages(root, base, tip, &request.brought)
                .map_err(|error| error.to_string())?,
        );
    }
    Ok(messages
        .iter()
        .flat_map(|message| parse_commit_suppressions(message))
        .collect())
}

/// The approval the forge's answers carry for the judged commit, read where the
/// caller handed them in. It is asked for only where it can accept something:
/// under `--strict`, which honours no allowance without it, over a `--base`
/// range, whose commits carry the trailers a reviewer read, and never beside a
/// message file, which holds a message no reviewer saw. The tree a `--base` run
/// judges is the working tree, and in CI that is the checkout of the commit the
/// answers were read for.
pub(super) fn approval(root: &Path, request: &Request) -> Result<Option<Approval>, String> {
    let Some(path) = &request.reviews else {
        return Ok(None);
    };
    if !request.strict {
        return Err("--reviews lets a reviewer accept the trailers --strict would refuse, and without --strict every allowance is honoured already. pass --strict, or drop --reviews.".to_string());
    }
    if request.base.is_none() {
        return Err("--reviews accepts the trailers of the commits a reviewer approved, and only a --base range has commits. pass --base.".to_string());
    }
    if request.message_file.is_some() {
        return Err("--reviews accepts the trailers of the commits a reviewer approved, and --message-file names a message no reviewer saw. pass one.".to_string());
    }
    let answers = fs::read(path)
        .map_err(|error| format!("{error} --reviews must name a file weeder can read."))?;
    let tip = request.tip.as_deref().unwrap_or("HEAD");
    // The commit judged, and the head it merges where it is the merge a forge
    // checks a pull request out as: the second of its two parents.
    let covered = match git::commit_and_parents(root, tip)
        .map_err(|error| error.to_string())?
        .as_slice()
    {
        [commit, _, head] => vec![commit.clone(), head.clone()],
        [commit, ..] => vec![commit.clone()],
        [] => Vec::new(),
    };
    review::approval(&answers, &covered).map_err(|error| error.to_string())
}

/// A `weeder-allow` with no reason gives weeder nothing to allow it against, so
/// under `--strict` the file goes unjudged rather than judged on a guess.
pub(super) fn refusal(unreadable: &InlineSuppressionError) -> String {
    format!(
        "{} under --strict weeder will not judge a file whose suppression it cannot read.",
        complaint(unreadable)
    )
}

pub(super) fn complaint(error: &InlineSuppressionError) -> String {
    format!(
        "{}:{} carries a {MARKER} weeder cannot read: {}. write it as `{MARKER} {}: the reason`.",
        error.path,
        error.line,
        error.message,
        if error.rule.is_empty() {
            "RULE"
        } else {
            &error.rule
        }
    )
}
