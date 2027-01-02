//! The findings of a run as SARIF 2.1.0, the log a machine reads, and the exit
//! codes the contract names. `table` writes the same findings for a person.

use serde::Serialize;

use crate::core::catalogue::{self, Rule};
use crate::core::finding::{Finding, Level};
use crate::core::shape::Shape;

/// The SARIF version every log declares.
pub const SARIF_VERSION: &str = "2.1.0";
/// The `$schema` a consumer validates against; the same document is vendored at
/// `schemas/sarif-schema-2.1.0.json` so validation never needs the network.
pub const SCHEMA_URI: &str =
    "https://docs.oasis-open.org/sarif/sarif/v2.1.0/errata01/os/schemas/sarif-schema-2.1.0.json";
/// The tool component's name.
pub const TOOL_NAME: &str = "weeder";
/// Where a rule is documented, relative to the repository root.
pub const RULES_DOC: &str = "docs/rules.md";

/// Clean, or warnings only.
pub const EXIT_CLEAN: i32 = 0;
/// At least one block-level result.
pub const EXIT_BLOCKED: i32 = 2;
/// weeder could not run, so the gate fails closed.
pub const EXIT_COULD_NOT_RUN: i32 = 3;

/// Whether the run reached a judgement at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Ran,
    CouldNotRun { reason: String },
}

/// What a face knows and the core does not: the binary's version, the rules it
/// runs, where they are documented, and whether the run got that far. The log
/// declares those of its rules that a result names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Context {
    pub tool_version: String,
    pub catalogue: Vec<Rule>,
    /// The rules the repository declared for itself, `[[shapes]]`.
    pub shapes: Vec<Shape>,
    /// An absolute URI that `docs/rules.md#<id>` resolves against. SARIF wants
    /// an absolute `helpUri`, so without a base weeder writes no `helpUri` at all
    /// rather than a relative one no consumer would accept.
    pub docs_base: Option<String>,
    pub outcome: Outcome,
}

impl Context {
    /// A run of the whole catalogue that reached a judgement.
    pub fn new(tool_version: impl Into<String>) -> Self {
        Self {
            tool_version: tool_version.into(),
            catalogue: catalogue::rules().to_vec(),
            shapes: Vec::new(),
            docs_base: None,
            outcome: Outcome::Ran,
        }
    }

    pub fn with_docs_base(mut self, base: impl Into<String>) -> Self {
        self.docs_base = Some(base.into());
        self
    }

    pub fn with_catalogue(mut self, catalogue: Vec<Rule>) -> Self {
        self.catalogue = catalogue;
        self
    }

    pub fn with_shapes(mut self, shapes: &[Shape]) -> Self {
        self.shapes = shapes.to_vec();
        self
    }

    pub fn could_not_run(mut self, reason: impl Into<String>) -> Self {
        self.outcome = Outcome::CouldNotRun {
            reason: reason.into(),
        };
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SarifLevel {
    Error,
    Warning,
    Note,
}

impl SarifLevel {
    pub(crate) fn word(self) -> &'static str {
        match self {
            SarifLevel::Error => "error",
            SarifLevel::Warning => "warning",
            SarifLevel::Note => "note",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Text {
    pub text: String,
}

impl Text {
    fn new(text: impl Into<String>) -> Self {
        Self { text: text.into() }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Log {
    #[serde(rename = "$schema")]
    pub schema: String,
    pub version: String,
    pub runs: Vec<Run>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Run {
    pub tool: Tool,
    pub invocations: Vec<Invocation>,
    pub results: Vec<SarifResult>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Tool {
    pub driver: Driver,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Driver {
    pub name: String,
    pub version: String,
    pub rules: Vec<ReportingDescriptor>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportingDescriptor {
    pub id: String,
    pub short_description: Text,
    pub full_description: Text,
    pub default_configuration: ReportingConfiguration,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help_uri: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub properties: Option<RuleProperties>,
}

/// Who a rule belongs to, written only where that is not weeder: the
/// repository stated it, and weeder's calibration has never measured it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RuleProperties {
    pub origin: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReportingConfiguration {
    pub level: SarifLevel,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Invocation {
    pub execution_successful: bool,
    pub exit_code: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_execution_notifications: Option<Vec<Notification>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Notification {
    pub level: SarifLevel,
    pub message: Text,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SarifResult {
    pub rule_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule_index: Option<usize>,
    pub level: SarifLevel,
    pub message: Text,
    pub locations: Vec<Location>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fixes: Option<Vec<SarifFix>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suppressions: Option<Vec<SarifSuppression>>,
    pub properties: ResultProperties,
}

/// What a consumer needs about a result that SARIF has no field of its own for.
/// The path is already in the location; it is repeated here because aggregating
/// per file is the first thing every consumer does, and reaching three levels
/// into a location to do it is how a consumer ends up parsing weeder wrong.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResultProperties {
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Location {
    pub physical_location: PhysicalLocation,
    /// What was found here, where the result tells an act and the words for
    /// this place are its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<Text>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub properties: Option<LocationProperties>,
}

/// The rule that found a place, written only where it is not the rule the
/// result goes by: one act two rules saw is told once, by the first of them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocationProperties {
    pub rule: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhysicalLocation {
    pub artifact_location: ArtifactLocation,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region: Option<SarifRegion>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ArtifactLocation {
    pub uri: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SarifRegion {
    pub start_line: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_line: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SarifFix {
    pub description: Text,
    pub artifact_changes: Vec<ArtifactChange>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactChange {
    pub artifact_location: ArtifactLocation,
    pub replacements: Vec<Replacement>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Replacement {
    pub deleted_region: SarifRegion,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inserted_content: Option<Text>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SarifSuppression {
    pub kind: String,
    pub justification: String,
}

/// Findings and what the face knows, as one SARIF run.
///
/// A finding that tells an act done in many places is one result with a
/// location for each, which is what SARIF keeps the list for: a problem put
/// right only by a change at every one of them.
///
/// The tool component declares the rules the results name and no others, in
/// catalogue order, and after them the repository's own shapes. SARIF asks no
/// more of it, and every run an agent makes arrives through a pipe as this log: the whole catalogue is several hundred
/// lines read for a run that found nothing. `weeder rules` prints all of it.
pub fn render(findings: &[Finding], context: &Context) -> Log {
    let named = |id: &str| findings.iter().any(|finding| finding.rules().contains(&id));
    let rules: Vec<ReportingDescriptor> = context
        .catalogue
        .iter()
        .filter(|rule| named(rule.id))
        .map(|rule| descriptor(rule, context.docs_base.as_deref()))
        .chain(
            context
                .shapes
                .iter()
                .filter(|shape| named(&shape.id))
                .map(declared),
        )
        .collect();
    let mut results: Vec<SarifResult> = findings
        .iter()
        .map(|finding| result(finding, &rules))
        .collect();
    results.sort_by(|left, right| sort_key(left).cmp(&sort_key(right)));
    let invocation = match &context.outcome {
        Outcome::Ran => Invocation {
            execution_successful: true,
            exit_code: if results.iter().any(|r| r.level == SarifLevel::Error) {
                EXIT_BLOCKED
            } else {
                EXIT_CLEAN
            },
            tool_execution_notifications: None,
        },
        Outcome::CouldNotRun { reason } => Invocation {
            execution_successful: false,
            exit_code: EXIT_COULD_NOT_RUN,
            tool_execution_notifications: Some(vec![Notification {
                level: SarifLevel::Error,
                message: Text::new(reason),
            }]),
        },
    };

    Log {
        schema: SCHEMA_URI.to_string(),
        version: SARIF_VERSION.to_string(),
        runs: vec![Run {
            tool: Tool {
                driver: Driver {
                    name: TOOL_NAME.to_string(),
                    version: context.tool_version.clone(),
                    rules,
                },
            },
            invocations: vec![invocation],
            results,
        }],
    }
}

/// The order law: file, then line, then rule id, and the message where a file,
/// a line and a rule still name two results. Fixing the order here, once, is
/// what lets weeder promise the same bytes on two runs: a detector may report in
/// whatever order suits it, a face may add findings from several passes, and the
/// log still comes out the same. A finding with no region points at the whole
/// file and sorts at line zero, above every line in it. The message closes the
/// order so that no two results can be told apart by position alone, results
/// that tie on all four are the same bytes, so their order cannot be read.
fn sort_key(result: &SarifResult) -> (&str, u32, &str, &str) {
    let place = result
        .locations
        .first()
        .map(|location| &location.physical_location);
    (
        place
            .map(|place| place.artifact_location.uri.as_str())
            .unwrap_or_default(),
        place
            .and_then(|place| place.region.as_ref())
            .map(|region| region.start_line)
            .unwrap_or(0),
        result.rule_id.as_str(),
        result.message.text.as_str(),
    )
}

/// A log as the JSON a consumer reads. Serializing cannot fail: every field is
/// a string, a number, a bool, or a struct of those, so there is no map with a
/// non-string key and no floating-point value to reject.
pub fn to_json(log: &Log) -> String {
    serde_json::to_string_pretty(log).expect("a log holds only values serde_json can write")
}

/// A finding's three parts as every report reads them: what was found, why it
/// matters, and the next action, each trimmed. The table lays them out on lines
/// of their own, the log joins them into one message, and the pull-request
/// comment gives each a line, so there is one reading of a finding's parts.
pub(crate) fn parts(finding: &Finding) -> [&str; 3] {
    [
        finding.message.what.trim(),
        finding.message.why.trim(),
        finding.message.next.trim(),
    ]
}

/// Blocks first, then warnings, then notes: the order a person reads in, which
/// the table and the pull-request comment share.
pub(crate) fn rank(level: SarifLevel) -> u8 {
    match level {
        SarifLevel::Error => 0,
        SarifLevel::Warning => 1,
        SarifLevel::Note => 2,
    }
}

fn descriptor(rule: &Rule, docs_base: Option<&str>) -> ReportingDescriptor {
    ReportingDescriptor {
        id: rule.id.to_string(),
        short_description: Text::new(rule.short_description),
        full_description: Text::new(rule.full_description),
        default_configuration: ReportingConfiguration {
            level: sarif_level(rule.default_level),
        },
        help_uri: docs_base.map(|base| help_uri(base, rule.id)),
        properties: None,
    }
}

/// The origin of a rule the repository declared, as a log and `weeder rules`
/// both write it.
pub const REPOSITORY: &str = "repository";

/// A repository's own shape, as the rule its findings name. It has no help
/// address, because weeder's pages say nothing about it.
fn declared(shape: &Shape) -> ReportingDescriptor {
    ReportingDescriptor {
        id: shape.id.clone(),
        short_description: Text::new(&shape.name),
        full_description: Text::new(shape.described()),
        default_configuration: ReportingConfiguration {
            level: sarif_level(shape.level),
        },
        help_uri: None,
        properties: Some(RuleProperties {
            origin: REPOSITORY.to_string(),
        }),
    }
}

/// Where a rule's section is, under an address the docs sit beneath. The log's
/// `helpUri` and the comment's link to a rule are both this.
pub(crate) fn help_uri(docs_base: &str, id: &str) -> String {
    let separator = if docs_base.ends_with('/') { "" } else { "/" };
    format!("{docs_base}{separator}{RULES_DOC}#{id}")
}

fn result(finding: &Finding, rules: &[ReportingDescriptor]) -> SarifResult {
    let told = finding.told();
    let alike = told
        .iter()
        .all(|one| one.message.what == told[0].message.what);
    SarifResult {
        rule_id: finding.rule.clone(),
        rule_index: rules.iter().position(|rule| rule.id == finding.rule),
        level: sarif_level(finding.level),
        message: Text::new(message(finding)),
        locations: told
            .iter()
            .map(|one| Location {
                physical_location: PhysicalLocation {
                    artifact_location: ArtifactLocation {
                        uri: one.path.clone(),
                    },
                    region: sarif_region(one),
                },
                message: (!alike).then(|| Text::new(one.message.what.trim())),
                properties: (one.rule != finding.rule).then(|| LocationProperties {
                    rule: one.rule.clone(),
                }),
            })
            .collect(),
        fixes: sarif_fix(told).map(|fix| vec![fix]),
        suppressions: finding.suppressed.as_ref().map(|suppression| {
            vec![SarifSuppression {
                kind: "inSource".to_string(),
                justification: suppression.reason.clone(),
            }]
        }),
        properties: ResultProperties {
            path: finding.path.clone(),
        },
    }
}

/// The one fix for everything a finding tells, because SARIF reads the entries
/// of `fixes` as alternatives to one another: a change for each file, with an
/// edit at each place in it. Two rules that name one place name one edit.
fn sarif_fix(told: &[Finding]) -> Option<SarifFix> {
    let fixed = |one: &Finding| one.fix.clone().zip(sarif_region(one));
    let (fix, _) = told.iter().find_map(fixed)?;
    let mut artifact_changes: Vec<ArtifactChange> = Vec::new();
    for one in told {
        let Some((fix, deleted_region)) = fixed(one) else {
            continue;
        };
        let edit = Replacement {
            deleted_region,
            inserted_content: fix.replacement.as_ref().map(Text::new),
        };
        // The places of an act stand in order of their files.
        match artifact_changes.last_mut() {
            Some(change) if change.artifact_location.uri == one.path => {
                if !change.replacements.contains(&edit) {
                    change.replacements.push(edit);
                }
            }
            _ => artifact_changes.push(ArtifactChange {
                artifact_location: ArtifactLocation {
                    uri: one.path.clone(),
                },
                replacements: vec![edit],
            }),
        }
    }
    Some(SarifFix {
        description: Text::new(fix.description),
        artifact_changes,
    })
}

fn sarif_region(finding: &Finding) -> Option<SarifRegion> {
    region(finding).map(|region| SarifRegion {
        start_line: region.start_line,
        end_line: (region.end_line > region.start_line).then_some(region.end_line),
    })
}

/// SARIF counts lines from one, so a finding whose region starts at line zero
/// carries no region and points at the file instead.
pub(crate) fn region(finding: &Finding) -> Option<&crate::core::finding::Region> {
    finding
        .region
        .as_ref()
        .filter(|region| region.start_line >= 1)
}

pub(crate) fn sarif_level(level: Level) -> SarifLevel {
    match level {
        Level::Block => SarifLevel::Error,
        Level::Warn => SarifLevel::Warning,
        Level::Note => SarifLevel::Note,
    }
}

/// What was found, why it matters, then the next action, in that order, and
/// after them the other places of an act done in several. `locations` holds
/// every one, and a reader that takes a result for one place, as GitHub's code
/// scanning does, opens the first and shows this text.
fn message(finding: &Finding) -> String {
    let mut said: Vec<String> = parts(finding)
        .iter()
        .filter(|part| !part.is_empty())
        .map(|part| part.to_string())
        .collect();
    if let [_, others @ ..] = places(finding).as_slice() {
        if !others.is_empty() {
            said.push(format!("also at {}.", others.join(", ")));
        }
    }
    said.join(" ")
}

/// Every place a finding tells, each once, as `path:line`, or the path alone
/// for a whole file.
pub(crate) fn places(finding: &Finding) -> Vec<String> {
    let mut places: Vec<String> = finding
        .told()
        .iter()
        .map(|one| match region(one) {
            Some(region) => format!("{}:{}", one.path, region.start_line),
            None => one.path.clone(),
        })
        .collect();
    places.dedup();
    places
}
