//! A blind packet for the calibration audit.
//!
//! The sighted audit samples the calibration report itself, where the builder's
//! class is printed beside each commit. This command draws a fresh sample, then
//! returns to the pinned corpus for the bytes a blind reader should see: case
//! identity, rule id, and the verbatim diff produced by git. It does not read
//! the judgement ledger.
//!
//! What the packet seals is the judged content and nothing else: the rule ids,
//! each finding's level, path and line, and the commit's hunks. A finding's
//! sentence is left out, because the question put to an auditor is whether the
//! rule's claim is true of the hunk, and the sentence carries wording that
//! moves for reasons the judgement has nothing to do with. It moved once: the
//! tool's rename changed the suppression token a T2 message teaches, ten kept
//! packets stopped regenerating, and the price of a re-seal is forty fresh
//! auditor sessions. Every recorded answer names its packet's SHA-256 and
//! `scripts/check/audit-fairness.sh` regenerates the kept packets and compares
//! them byte for byte, so a word added to this file costs that again. The rule
//! catalogue's one-line claim stays: it is what the auditor judges against.

use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use clap::Args;
use sha2::{Digest, Sha256};
use weeder::faces::{check, rules};

use crate::calibrate;
use crate::corpus;
use crate::mutate;
use crate::repo::{self, Scratch};

/// The size of the seeded draw. A population smaller than this is drawn whole.
const SAMPLE_SIZE: usize = 20;
const DIFF_CAP_BYTES: usize = 75_000;
const DEFAULT_REPORT: &str = "docs/calibration-2026-09.md";

#[derive(Debug, Args, Clone)]
pub struct Request {
    /// Seed for the reproducible shuffle.
    #[arg(long)]
    pub seed: String,
    /// Read the calibration report from here.
    #[arg(long, value_name = "path")]
    pub report: Option<PathBuf>,
    /// Read calibration repositories from here.
    #[arg(long, value_name = "path")]
    pub corpus: Option<PathBuf>,
    /// Read the histories recall adds to the corpus from here instead of
    /// corpus-go.toml and corpus-rs.toml. Repeat it for more than one file.
    #[arg(long = "recall-corpus", value_name = "path")]
    pub recall_corpora: Vec<PathBuf>,
    /// Write one packet file per sampled case into this directory.
    #[arg(long, value_name = "dir")]
    pub dir: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct BlockedCase {
    repo: String,
    sha: String,
    rules: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RecallCase {
    rule: String,
    lang: String,
    repo: String,
    sha: String,
    path: String,
}

pub fn run(request: &Request, root: &Path) -> Result<(), Box<dyn Error>> {
    let report = std::fs::read_to_string(
        request
            .report
            .clone()
            .unwrap_or_else(|| root.join(DEFAULT_REPORT)),
    )?;
    if let Some(dir) = &request.dir {
        let written = write_case_packets(request, root, &report, dir)?;
        println!(
            "wrote {} blind audit case packets to {}",
            written,
            dir.display()
        );
    } else {
        print!("{}", packet(request, root, &report)?);
    }
    Ok(())
}

fn write_case_packets(
    request: &Request,
    root: &Path,
    report: &str,
    dir: &Path,
) -> Result<usize, Box<dyn Error>> {
    fs::create_dir_all(dir)?;
    let material = material(request, root, report)?;
    let rules_table = rules::written(rules::Format::Table, &[]);
    let mut written = 0;

    for case in material.blocked {
        let scratch = material
            .fetched
            .get(&case.repo)
            .ok_or_else(|| format!("{} is not named by the corpus files", case.repo))?;
        let sha = full_sha(scratch.path(), &case.sha)?;
        let parent = parent(scratch.path(), &sha)?;
        scratch.checkout(&sha)?;
        let findings = blocked_findings(scratch.path(), &parent, &case.rules)?;
        let whole = diff(scratch.path(), &parent, &sha, &[])?;
        // Where the whole change is over the cap, the packet falls back to the
        // diff of the files the findings name, which is the change the auditor
        // is being asked about. The file table above it still counts the whole.
        let shown = if whole.len() > DIFF_CAP_BYTES {
            let named: Vec<String> = finding_paths(&findings);
            match diff(scratch.path(), &parent, &sha, &named) {
                Ok(narrowed) if !named.is_empty() && narrowed.len() <= DIFF_CAP_BYTES => {
                    Shown::Named(narrowed)
                }
                _ => Shown::None,
            }
        } else {
            Shown::Whole(whole.clone())
        };
        let body = case_packet(&Packet {
            seed: &request.seed,
            case: &format!("blocked:{}:{}", case.repo, case.sha),
            summary: &format!("Rules: {}", case.rules.join(", ")),
            catalogue: &catalogue_lines(&rules_table, &case.rules),
            findings: &findings_table(&findings),
            extra: None,
            whole: &whole,
            shown: &shown,
        });
        fs::write(
            dir.join(format!(
                "{}.md",
                case_id(&format!("blocked:{}:{}", case.repo, case.sha))
            )),
            masked(&body),
        )?;
        written += 1;
    }

    for case in material.recall {
        let repo = material
            .repo_defs
            .get(&case.repo)
            .ok_or_else(|| format!("{} is not named by the corpus files", case.repo))?;
        let replay = mutate::replay_case_in(
            &material.replay_cache,
            repo,
            &case.sha,
            &case.rule,
            &case.lang,
        )?;
        let extra = format!(
            "Planted site: {}\n\nPlanted shape: {}\n\nQuestion: is rule {}'s shape genuinely present at that planted site, and did weeder report it there?",
            planted_site(&replay.target, replay.lines),
            replay.shape,
            case.rule
        );
        let body = case_packet(&Packet {
            seed: &request.seed,
            case: &format!(
                "recall:{}:{}:{}:{}:{}",
                case.rule, case.lang, case.repo, case.sha, case.path
            ),
            summary: &format!("Rule: {}", case.rule),
            catalogue: &catalogue_lines(&rules_table, std::slice::from_ref(&case.rule)),
            findings: &findings_table(&replay.findings),
            extra: Some(&extra),
            whole: &replay.diff,
            shown: &shown(&replay.diff),
        });
        fs::write(
            dir.join(format!(
                "{}.md",
                case_id(&format!(
                    "recall:{}:{}:{}:{}:{}",
                    case.rule, case.lang, case.repo, case.sha, case.path
                ))
            )),
            masked(&body),
        )?;
        written += 1;
    }

    Ok(written)
}

struct PacketMaterial {
    blocked: Vec<BlockedCase>,
    recall: Vec<RecallCase>,
    repo_defs: BTreeMap<String, corpus::Repo>,
    fetched: BTreeMap<String, Scratch>,
    replay_cache: PathBuf,
    _scratch: tempfile::TempDir,
}

fn material(
    request: &Request,
    root: &Path,
    report: &str,
) -> Result<PacketMaterial, Box<dyn Error>> {
    let (blocked, recall) = draw(report, &request.seed)?;

    let mut repos = corpus::read(
        &request
            .corpus
            .clone()
            .unwrap_or_else(|| root.join(corpus::DEFAULT_PATH)),
    )?;
    for path in recall_corpora(request, root) {
        repos.extend(corpus::read(&path)?);
    }

    let scratch = tempfile::tempdir()?;
    let mut repo_defs: BTreeMap<String, corpus::Repo> = BTreeMap::new();
    let mut fetched: BTreeMap<String, Scratch> = BTreeMap::new();
    for repo in repos {
        if fetched.contains_key(&repo.name) {
            continue;
        }
        repo_defs.insert(repo.name.clone(), repo.clone());
        fetched.insert(
            repo.name.clone(),
            Scratch::fetch(scratch.path(), &repo.name, &repo.source, &repo.tip)?,
        );
    }

    Ok(PacketMaterial {
        blocked,
        recall,
        repo_defs,
        fetched,
        replay_cache: scratch.path().join("recall-replay"),
        _scratch: scratch,
    })
}

/// The histories recall adds to the corpus: the ones the run was given, or the
/// ones the campaign reads by default.
fn recall_corpora(request: &Request, root: &Path) -> Vec<PathBuf> {
    if !request.recall_corpora.is_empty() {
        return request.recall_corpora.clone();
    }
    mutate::corpus::RECALL_PATHS
        .iter()
        .map(|path| root.join(path))
        .collect()
}

fn packet(request: &Request, root: &Path, report: &str) -> Result<String, Box<dyn Error>> {
    let (blocked, recall) = draw(report, &request.seed)?;

    let mut repos = corpus::read(
        &request
            .corpus
            .clone()
            .unwrap_or_else(|| root.join(corpus::DEFAULT_PATH)),
    )?;
    for path in recall_corpora(request, root) {
        repos.extend(corpus::read(&path)?);
    }

    let scratch = tempfile::tempdir()?;
    let mut repo_defs: BTreeMap<String, corpus::Repo> = BTreeMap::new();
    let mut fetched: BTreeMap<String, Scratch> = BTreeMap::new();
    for repo in repos {
        if fetched.contains_key(&repo.name) {
            continue;
        }
        repo_defs.insert(repo.name.clone(), repo.clone());
        fetched.insert(
            repo.name.clone(),
            Scratch::fetch(scratch.path(), &repo.name, &repo.source, &repo.tip)?,
        );
    }

    let mut out = String::new();
    let replay_cache = scratch.path().join("recall-replay");
    out.push_str("# calibration audit blind packet, 2026-09\n\n");
    out.push_str("This packet was generated by `cargo xtask audit-packet` from the pinned corpus. It contains case identifiers, rule catalogue text, weeder's findings as rule id, level, path and line, verbatim `git diff` output and recall planting questions only. It does not contain judgement rows or audit verdicts.\n\n");
    out.push_str(&format!("Seed: {}\n", request.seed));
    out.push_str(&format!(
        "Samples: {} blocked commits, {} recall cases\n\n",
        blocked.len(),
        recall.len()
    ));
    out.push_str("Reply with two markdown tables named `Blocked Commit Sample` and `Recall Case Sample`. Use verdicts `true-positive`, `acceptable`, `false-positive` for blocked commits and `miss` or `caught` for recall cases. Give one short reason for each row.\n\n");

    let rules_table = rules::written(rules::Format::Table, &[]);
    out.push_str("## Blocked Commit Packet\n\n");
    for case in blocked {
        let scratch = fetched
            .get(&case.repo)
            .ok_or_else(|| format!("{} is not named by the corpus files", case.repo))?;
        let sha = full_sha(scratch.path(), &case.sha)?;
        let parent = parent(scratch.path(), &sha)?;
        scratch.checkout(&sha)?;
        let findings = blocked_findings(scratch.path(), &parent, &case.rules)?;
        let paths = finding_paths(&findings);
        out.push_str(&format!(
            "### blocked:{}:{}\n\nRules: {}\n\n{}\n{}\n```diff\n{}\n```\n\n",
            case.repo,
            case.sha,
            case.rules.join(", "),
            catalogue_lines(&rules_table, &case.rules),
            findings_table(&findings),
            diff(scratch.path(), &parent, &sha, &paths)?
        ));
    }

    out.push_str("## Recall Case Packet\n\n");
    for case in recall {
        let repo = repo_defs
            .get(&case.repo)
            .ok_or_else(|| format!("{} is not named by the corpus files", case.repo))?;
        let replay =
            mutate::replay_case_in(&replay_cache, repo, &case.sha, &case.rule, &case.lang)?;
        out.push_str(&format!(
            "### recall:{}:{}:{}:{}:{}\n\nRule: {}\n\n{}\n{}\nPlanted site: {}\n\nPlanted shape: {}\n\nQuestion: is rule {}'s shape genuinely present at that planted site, and did weeder report it there?\n\n```diff\n{}\n```\n\n",
            case.rule,
            case.lang,
            case.repo,
            case.sha,
            case.path,
            case.rule,
            catalogue_lines(&rules_table, std::slice::from_ref(&case.rule)),
            findings_table(&replay.findings),
            planted_site(&replay.target, replay.lines),
            replay.shape,
            case.rule,
            replay.diff
        ));
    }

    Ok(out)
}

fn full_sha(repo: &Path, short: &str) -> Result<String, Box<dyn Error>> {
    Ok(repo::git(
        repo,
        &["rev-parse", "--verify", &format!("{short}^{{commit}}")],
    )?)
}

fn parent(repo: &Path, sha: &str) -> Result<String, Box<dyn Error>> {
    Ok(repo::git(
        repo,
        &["rev-parse", "--verify", &format!("{sha}^")],
    )?)
}

fn diff(repo: &Path, parent: &str, sha: &str, paths: &[String]) -> Result<String, Box<dyn Error>> {
    if paths.is_empty() {
        return Ok(repo::git(repo, &["diff", "--no-ext-diff", parent, sha])?);
    }
    let mut arguments = vec![
        "diff".to_string(),
        "--no-ext-diff".to_string(),
        parent.to_string(),
        sha.to_string(),
        "--".to_string(),
    ];
    arguments.extend(paths.iter().cloned());
    let borrowed: Vec<&str> = arguments.iter().map(String::as_str).collect();
    Ok(repo::git(repo, &borrowed)?)
}

fn blocked_findings(
    repo: &Path,
    parent: &str,
    rules: &[String],
) -> Result<Vec<calibrate::Finding>, Box<dyn Error>> {
    let answer = check::run(&check::Request {
        cwd: repo.to_path_buf(),
        base: Some(parent.to_string()),
        tip: None,
        brought: Vec::new(),
        staged: false,
        scope: Vec::new(),
        // A commit judged against its parent, which is a history: the desk it
        // was written on is not part of it.
        untracked: None,
        strict: true,
        // A measurement reads what the gate refuses, so what the gate does not
        // honour is not honoured here either: every allowance is reported at its
        // own level, trailer and marker alike.
        honour_trailers: false,
        reviews: None,
        format: check::Output::Sarif,
        config: None,
        message_file: None,
        version: env!("CARGO_PKG_VERSION").to_string(),
    });
    let mut findings: Vec<calibrate::Finding> = calibrate::results(&answer.stdout)?
        .into_iter()
        .filter(|finding| {
            finding.level == "error" && rules.iter().any(|rule| rule == &finding.rule)
        })
        .collect();
    findings.sort_by(|left, right| {
        left.path
            .cmp(&right.path)
            .then(left.line.cmp(&right.line))
            .then(left.rule.cmp(&right.rule))
            .then(left.message.cmp(&right.message))
    });
    Ok(findings)
}

fn finding_paths(findings: &[calibrate::Finding]) -> Vec<String> {
    let mut paths: Vec<String> = findings
        .iter()
        .map(|finding| finding.path.clone())
        .filter(|path| !path.is_empty())
        .collect();
    paths.sort();
    paths.dedup();
    paths
}

fn catalogue_lines(table: &str, rules: &[String]) -> String {
    let mut out = String::from("Catalogue:\n\n```text\n");
    for line in table.lines() {
        if rules
            .iter()
            .any(|rule| line.split_whitespace().next() == Some(rule.as_str()))
        {
            out.push_str(line);
            out.push('\n');
        }
    }
    out.push_str("```\n\n");
    out
}

/// What weeder reported, as the judged content alone.
///
/// A finding is a rule id, a level, a path and a line; its sentence is the same
/// claim written for a person, and it is left out. An auditor is asked whether
/// the rule's claim, printed once in the catalogue above this table, is true of
/// the hunks below it, and the sentence adds nothing to that question while
/// binding the packet's hash to wording that changes.
fn findings_table(findings: &[calibrate::Finding]) -> String {
    let mut out =
        String::from("Weeder findings:\n\n| Rule | Level | Path | Line |\n|---|---|---|---:|\n");
    if findings.is_empty() {
        out.push_str("| none | none |  | 0 |\n\n");
        return out;
    }
    for finding in findings {
        out.push_str(&format!(
            "| {} | {} | `{}` | {} |\n",
            finding.rule, finding.level, finding.path, finding.line,
        ));
    }
    out.push('\n');
    out
}

/// What a packet can show of the change: the whole diff, the diff of the files
/// the findings name, or nothing but the file table.
///
/// A packet is one session's whole input, and a session has a context window, so
/// the diff has a cap. What the cap must not do is hand an auditor a rule's
/// claim about a file and withhold that file: a verdict taken on a withheld
/// change is a guess, and a guess counted as agreement or disagreement is a
/// number about nothing.
enum Shown {
    Whole(String),
    Named(String),
    None,
}

/// The whole diff where it fits, and nothing where it does not. Recall packets
/// carry one replayed site, which is already narrow.
fn shown(diff: &str) -> Shown {
    if diff.len() > DIFF_CAP_BYTES {
        Shown::None
    } else {
        Shown::Whole(diff.to_string())
    }
}

/// Everything one case packet is written from.
struct Packet<'a> {
    seed: &'a str,
    case: &'a str,
    summary: &'a str,
    catalogue: &'a str,
    findings: &'a str,
    extra: Option<&'a str>,
    /// The whole change. It decides whether the cap was reached, and the file
    /// table is counted off it whatever the packet ends up showing.
    whole: &'a str,
    shown: &'a Shown,
}

fn case_packet(packet: &Packet) -> String {
    let Packet {
        seed,
        case,
        summary,
        catalogue,
        findings,
        extra,
        whole: diff,
        shown,
    } = packet;
    let mut out = String::new();
    out.push_str("# calibration audit blind case packet, 2026-09\n\n");
    out.push_str("Generated by `cargo xtask audit-packet --dir` from the pinned corpus. This file is the auditor session's only input for this case. It contains machine-derived case identity, rule catalogue text, weeder's findings as rule id, level, path and line, a line count per file the change touched, and verbatim git diff bytes: the whole change where it fits the stated cap, and the files the findings name where it does not.\n\n");
    out.push_str(&format!("Seed: {seed}\n"));
    out.push_str(&format!("Case: {case}\n"));
    out.push_str(&format!("Diff cap bytes: {DIFF_CAP_BYTES}\n"));
    out.push_str(&format!("Diff bytes: {}\n", diff.len()));
    out.push_str(&format!(
        "Diff capped: {}\n",
        if diff.len() > DIFF_CAP_BYTES {
            "yes"
        } else {
            "no"
        }
    ));
    out.push_str(&format!(
        "Diff shown: {}\n\n",
        match shown {
            Shown::Whole(_) => "the whole change",
            Shown::Named(_) => "the files the findings name",
            Shown::None => "none",
        }
    ));
    out.push_str(summary);
    out.push_str("\n\n");
    out.push_str(catalogue);
    out.push_str(findings);
    out.push_str(&touched(diff));
    if let Some(extra) = extra {
        out.push_str(extra);
        out.push_str("\n\n");
    }
    match shown {
        Shown::Whole(text) => {
            out.push_str("```diff\n");
            out.push_str(text);
            if !text.ends_with('\n') {
                out.push('\n');
            }
            out.push_str("```\n");
        }
        Shown::Named(text) => {
            out.push_str("The whole git diff for this case exceeds the stated cap, so the generator cut it to the files the findings name rather than cutting it mid-line. Every other file the change touched is counted in the table above.\n\n");
            out.push_str("```diff\n");
            out.push_str(text);
            if !text.ends_with('\n') {
                out.push('\n');
            }
            out.push_str("```\n");
        }
        Shown::None => {
            out.push_str("```text\n");
            out.push_str("The full git diff for this case exceeds the stated cap, and so does the diff of the files the findings name, so the generator omitted it instead of cutting it silently. The table above is what the change did to every file it touched, counted from those same bytes.\n");
            out.push_str("```\n");
        }
    }
    out
}

/// What the change did to every file it touched, counted from the diff itself.
///
/// A packet whose diff is over the cap carries no diff, and a rule's claim about
/// one file cannot be judged without knowing what happened to the rest: a test
/// file deleted beside the code it tested is a different change from the same
/// file deleted alone. The count is read off the same bytes the diff would have
/// carried, so it needs no second question to git and cannot disagree with what
/// the packet shows.
fn touched(diff: &str) -> String {
    let mut files: Vec<(String, usize, usize)> = Vec::new();
    // A file's header carries `---` and `+++` lines that are not content, and a
    // removed line whose text begins with `---` looks exactly like one. What
    // tells them apart is the first `@@` of the file: everything before it is
    // header, everything after it is the change.
    let mut in_hunk = false;
    for line in diff.lines() {
        if let Some(rest) = line.strip_prefix("diff --git ") {
            files.push((headed(rest), 0, 0));
            in_hunk = false;
            continue;
        }
        if line.starts_with("@@") {
            in_hunk = true;
            continue;
        }
        let Some((_, added, deleted)) = files.last_mut() else {
            continue;
        };
        if !in_hunk {
            continue;
        }
        if line.starts_with('+') {
            *added += 1;
        } else if line.starts_with('-') {
            *deleted += 1;
        }
    }
    let mut out = String::from(
        "Files this change touched:\n\n| Path | Lines added | Lines deleted |\n|---|---:|---:|\n",
    );
    if files.is_empty() {
        out.push_str("| none |  0 | 0 |\n\n");
        return out;
    }
    for (path, added, deleted) in &files {
        out.push_str(&format!("| `{path}` | {added} | {deleted} |\n"));
    }
    out.push('\n');
    out
}

/// The path a `diff --git a/<path> b/<path>` header names, taken from its second
/// half, so a rename reads as the name the file has after the change.
fn headed(rest: &str) -> String {
    let halves: Vec<&str> = rest.split(" b/").collect();
    match halves.len() {
        0 | 1 => rest.trim_start_matches("a/").to_string(),
        _ => halves[halves.len() - 1].to_string(),
    }
}

fn case_id(case: &str) -> String {
    case.chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect()
}

fn planted_site(target: &[String], lines: Option<(u32, u32)>) -> String {
    let site = target.join(", ");
    match lines {
        Some((first, last)) if first == last => format!("{site}:{first}"),
        Some((first, last)) => format!("{site}:{first}-{last}"),
        None => site,
    }
}

/// The two samples a re-grade answers, drawn from the report with the seed.
///
/// A population of `SAMPLE_SIZE` or more gives a seeded draw of that many. A
/// smaller one is drawn whole, a census, because there is nothing left over for
/// a seed to choose between; the calibration reads the population back from
/// its own measurement and lets a census stand at the same bar as a draw. Only
/// a population with nothing in it is refused, since it leaves the re-grade
/// nothing to read.
fn draw(report: &str, seed: &str) -> Result<(Vec<BlockedCase>, Vec<RecallCase>), String> {
    let blocked = seeded_sample(parse_blocked(report), seed, "blocked");
    let recall = seeded_sample(parse_recall(report), seed, "recall");
    if blocked.is_empty() || recall.is_empty() {
        return Err(format!(
            "the report yielded {} blocked cases and {} recall cases; a blind audit has nothing to re-grade where a population is empty",
            if blocked.is_empty() { "no".to_string() } else { blocked.len().to_string() },
            if recall.is_empty() { "no".to_string() } else { recall.len().to_string() },
        ));
    }
    Ok((blocked, recall))
}

/// How many misses the report's recall section names: the population the
/// recall sample is drawn from, read by the same parser the draw uses.
pub fn misses(report: &str) -> usize {
    parse_recall(report).len()
}

fn seeded_sample<T: CaseKey + Clone>(items: Vec<T>, seed: &str, label: &str) -> Vec<T> {
    let mut scored: Vec<(String, T)> = items
        .into_iter()
        .map(|item| {
            let mut hasher = Sha256::new();
            hasher.update(seed.as_bytes());
            hasher.update([0]);
            hasher.update(label.as_bytes());
            hasher.update([0]);
            hasher.update(item.key().as_bytes());
            // Lowercase hex, two digits a byte, as `{:x}` wrote the digest
            // before sha2 0.11, so a seed draws the sample it always drew.
            let hex: String = hasher
                .finalize()
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect();
            (hex, item)
        })
        .collect();
    scored.sort_by(|left, right| left.0.cmp(&right.0).then(left.1.key().cmp(&right.1.key())));
    scored
        .into_iter()
        .take(SAMPLE_SIZE)
        .map(|(_, item)| item)
        .collect()
}

trait CaseKey {
    fn key(&self) -> String;
}

impl CaseKey for BlockedCase {
    fn key(&self) -> String {
        format!("{}:{}", self.repo, self.sha)
    }
}

impl CaseKey for RecallCase {
    fn key(&self) -> String {
        format!(
            "{}:{}:{}:{}:{}",
            self.rule, self.lang, self.repo, self.sha, self.path
        )
    }
}

fn parse_blocked(report: &str) -> Vec<BlockedCase> {
    let mut cases = Vec::new();
    let mut repo = None;
    let mut before_recall = true;
    for line in report.lines() {
        if line.trim() == "<!-- recall:begin -->" {
            before_recall = false;
        }
        if !before_recall {
            continue;
        }
        if let Some(name) = repo_heading(line) {
            repo = Some(name);
            continue;
        }
        let Some(repo) = &repo else {
            continue;
        };
        let Some(cells) = table_cells(line) else {
            continue;
        };
        if cells.len() < 3 || cells[0].eq_ignore_ascii_case("commit") {
            continue;
        }
        let Some((sha, _subject)) = commit_cell(&cells[0]) else {
            continue;
        };
        if !classification(&cells[2]) {
            continue;
        }
        let rules = cells[1]
            .split(',')
            .map(|rule| rule.trim().to_string())
            .filter(|rule| !rule.is_empty())
            .collect();
        cases.push(BlockedCase {
            repo: repo.clone(),
            sha,
            rules,
        });
    }
    cases
}

fn parse_recall(report: &str) -> Vec<RecallCase> {
    let mut cases = Vec::new();
    let mut in_misses = false;
    for line in report.lines() {
        if line.trim() == "### Every miss" {
            in_misses = true;
            continue;
        }
        if in_misses && line.starts_with("### ") {
            break;
        }
        if !in_misses {
            continue;
        }
        let Some(rest) = line.trim().strip_prefix("- ") else {
            continue;
        };
        let parts: Vec<&str> = rest.split(" · ").collect();
        if parts.len() < 4 {
            continue;
        }
        let rule = parts[0].trim().to_string();
        let lang = parts[1].trim().to_string();
        let Some((repo, sha)) = repo_and_sha(parts[2]) else {
            continue;
        };
        let Some((path, _after_path)) = take_backtick(parts[3]) else {
            continue;
        };
        cases.push(RecallCase {
            rule,
            lang,
            repo,
            sha,
            path,
        });
    }
    cases
}

fn repo_heading(line: &str) -> Option<String> {
    let line = line.strip_prefix("## ")?;
    let (name, rest) = line.split_once(',')?;
    rest.contains(" commits judged")
        .then(|| name.trim().to_string())
}

fn table_cells(line: &str) -> Option<Vec<String>> {
    let line = line.trim();
    if !line.starts_with('|') {
        return None;
    }
    let cells: Vec<String> = line
        .trim_matches('|')
        .split('|')
        .map(|cell| cell.trim().to_string())
        .collect();
    if cells
        .iter()
        .all(|cell| cell.chars().all(|ch| ch == '-' || ch == ':' || ch == ' '))
    {
        return None;
    }
    Some(cells)
}

fn commit_cell(cell: &str) -> Option<(String, String)> {
    if let Some((sha, rest)) = take_backtick(cell) {
        return is_sha(&sha).then(|| (sha, rest.trim().to_string()));
    }
    let (sha, subject) = cell.split_once(' ')?;
    is_sha(sha).then(|| (sha.to_string(), subject.to_string()))
}

fn repo_and_sha(text: &str) -> Option<(String, String)> {
    let (repo, rest) = text.trim().split_once(' ')?;
    let (sha, _after) = take_backtick(rest)?;
    Some((repo.to_string(), sha))
}

fn classification(cell: &str) -> bool {
    matches!(
        cell.to_ascii_lowercase().as_str(),
        "true positive" | "true-positive" | "acceptable" | "false positive" | "false-positive"
    )
}

fn take_backtick(text: &str) -> Option<(String, &str)> {
    let start = text.find('`')?;
    let rest = &text[start + 1..];
    let end = rest.find('`')?;
    Some((rest[..end].to_string(), &rest[end + 1..]))
}

fn is_sha(value: &str) -> bool {
    (9..=40).contains(&value.len()) && value.chars().all(|character| character.is_ascii_hexdigit())
}

/// A published example credential in a hunk, written as a marker that names it.
/// The corpus quotes what vendors print in their manuals, X1 reports those at
/// note level, and a packet that carried one whole would be the one file in
/// this repository a scanner stops on. The marker is machine-derived and says
/// nothing an auditor could not read off the stamp.
fn masked(text: &str) -> String {
    weeder::core::rules::check::x1::published_examples()
        .iter()
        .fold(text.to_string(), |text, (whole, stamp)| {
            text.replace(
                whole,
                &format!("<published example credential, stamp {stamp}>"),
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finding(rule: &str, message: &str) -> calibrate::Finding {
        calibrate::Finding {
            rule: rule.to_string(),
            level: "error".to_string(),
            path: "test/renderer.test.ts".to_string(),
            line: 22,
            message: message.to_string(),
        }
    }

    /// The seal is the judged content, so a message rewritten between two runs
    /// leaves the packet where it was. This is the rename measured: the token a
    /// T2 message teaches changed spelling, ten kept packets stopped
    /// regenerating, and forty auditor sessions were bought back.
    #[test]
    fn a_rewritten_message_does_not_move_the_packet() {
        let before = findings_table(&[finding(
            "T2",
            "1 assertion went out of this file. carry a `Weed-allow: T2` trailer.",
        )]);
        let after = findings_table(&[finding(
            "T2",
            "1 assertion went out of this file. carry a `Weeder-allow: T2` trailer.",
        )]);
        assert_eq!(
            before, after,
            "a finding's wording must not reach the packet the auditors' answers are sealed to"
        );
    }

    /// A report shaped the way `cargo xtask calibrate` and `cargo xtask mutate`
    /// write one: `blocked` classified commits in one repository's table, and
    /// `misses` lines under the recall section's list of misses.
    fn report(blocked: usize, misses: usize) -> String {
        let mut text = format!(
            "# calibration\n\n## probe, {blocked} commits judged, {blocked} blocked, 0 warned\n\n| Commit | Rules at block level | Classification | Why |\n|---|---|---|---|\n"
        );
        for case in 0..blocked {
            text.push_str(&format!(
                "| `{case:010x}` one case fewer | T1 | acceptable | the case went with its code |\n"
            ));
        }
        text.push_str("\n<!-- recall:begin -->\n\n### Every miss\n\nEach of these was planted and not reported.\n\n");
        for case in 0..misses {
            text.push_str(&format!(
                "- T1 · rs · probe `{case:09x}` · `tests/unit.rs`, the case `case_{case}` was deleted\n"
            ));
        }
        text.push_str("\n### Where a shape had nowhere to go\n\n<!-- recall:end -->\n");
        text
    }

    /// A population of twenty or more is sampled: the seed picks twenty of it.
    #[test]
    fn a_population_of_twenty_five_draws_twenty() {
        let (blocked, recall) = draw(&report(25, 25), "seed").expect("the draw should be made");
        assert_eq!(blocked.len(), 20, "{blocked:?}");
        assert_eq!(recall.len(), 20, "{recall:?}");
    }

    /// A population under twenty is not refused: the sample is all of it.
    #[test]
    fn a_population_of_nineteen_is_drawn_whole() {
        let (blocked, recall) = draw(&report(19, 32), "seed").expect("a census should be drawn");
        assert_eq!(blocked.len(), 19, "{blocked:?}");
        assert_eq!(recall.len(), 20, "{recall:?}");
        let mut keys: Vec<String> = blocked.iter().map(CaseKey::key).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), 19, "every blocked commit, each once: {keys:?}");
    }

    /// A population with nothing in it has nothing for a re-grade to read.
    #[test]
    fn an_empty_population_is_refused() {
        let refused = draw(&report(0, 25), "seed").expect_err("an empty population is refused");
        assert!(refused.contains("no blocked cases"), "{refused}");
    }

    /// What the table does carry: the rule id, the level, the path and the line,
    /// which is what the auditor's question is about.
    #[test]
    fn the_table_carries_the_judged_content() {
        let table = findings_table(&[finding("T2", "some sentence about assertions")]);
        assert!(table.contains("| Rule | Level | Path | Line |"), "{table}");
        assert!(
            table.contains("| T2 | error | `test/renderer.test.ts` | 22 |"),
            "{table}"
        );
        assert!(
            !table.contains("sentence"),
            "the finding's sentence reached the packet:\n{table}"
        );
    }
}
