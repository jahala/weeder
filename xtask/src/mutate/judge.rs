//! The binary, asked. Nothing in the campaign reads weeder's core directly: a
//! case is judged by running `weeder check` the way a gate runs it, and by
//! reading the SARIF that comes back.

use std::path::Path;
use std::process::Command;

use serde::Deserialize;

/// One result weeder reported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub rule: String,
    pub level: String,
    pub path: String,
    pub line: Option<u32>,
}

/// Run `weeder check --base <base> --strict` over the working tree and answer
/// with what it found. An exit of 3 is weeder saying it could not run, and that
/// is never a clean case.
pub fn check(
    binary: &Path,
    root: &Path,
    base: &str,
    arguments: &[String],
) -> Result<Vec<Finding>, String> {
    let output = Command::new(binary)
        .current_dir(root)
        .args(["check", "--base", base, "--strict", "--format", "sarif"])
        .args(arguments)
        .output()
        .map_err(|error| format!("{}: {error}", binary.display()))?;
    let code = output.status.code().unwrap_or(-1);
    if code == 3 || code < 0 {
        return Err(format!(
            "weeder could not run on {} at {base}: {}",
            root.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    parse(&text).map_err(|error| format!("weeder wrote SARIF weeder's own reader refused: {error}"))
}

#[derive(Deserialize)]
struct Log {
    runs: Vec<Run>,
}

#[derive(Deserialize)]
struct Run {
    results: Vec<Result_>,
}

#[derive(Deserialize)]
struct Result_ {
    #[serde(rename = "ruleId")]
    rule_id: String,
    level: Option<String>,
    #[serde(default)]
    locations: Vec<Location>,
}

#[derive(Deserialize)]
struct Location {
    #[serde(rename = "physicalLocation")]
    physical: Physical,
    properties: Option<Properties>,
}

/// What a place says of itself where another rule than the result's found it.
#[derive(Deserialize)]
struct Properties {
    rule: String,
}

#[derive(Deserialize)]
struct Physical {
    #[serde(rename = "artifactLocation")]
    artifact: Artifact,
    region: Option<Region>,
}

#[derive(Deserialize)]
struct Artifact {
    uri: String,
}

#[derive(Deserialize)]
struct Region {
    #[serde(rename = "startLine")]
    start_line: Option<u32>,
}

/// Every finding in the log. One act is one result however many places it
/// touched, and a case is planted in one of those places, so each place is read
/// as a finding of the rule that found it.
fn parse(text: &str) -> Result<Vec<Finding>, String> {
    let log: Log = serde_json::from_str(text).map_err(|error| error.to_string())?;
    let mut findings = Vec::new();
    for run in log.runs {
        for result in run.results {
            let level = result.level.unwrap_or_else(|| "warning".to_string());
            for location in result.locations {
                findings.push(Finding {
                    rule: location
                        .properties
                        .map_or_else(|| result.rule_id.clone(), |own| own.rule),
                    level: level.clone(),
                    path: location.physical.artifact.uri,
                    line: location.physical.region.and_then(|r| r.start_line),
                });
            }
        }
    }
    Ok(findings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_result_is_read_with_its_place() {
        let text = r#"{"runs":[{"results":[{"ruleId":"T3","level":"error","locations":[
            {"physicalLocation":{"artifactLocation":{"uri":"a.test.ts"},"region":{"startLine":4}}}]}]}]}"#;
        let findings = parse(text).expect("the SARIF to read");
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].rule, "T3");
        assert_eq!(findings[0].path, "a.test.ts");
        assert_eq!(findings[0].line, Some(4));
    }

    /// A case planted in the second place of an act, or found there by the
    /// other rule, is a case weeder caught.
    #[test]
    fn a_result_is_read_at_every_place_under_the_rule_that_found_it() {
        let text = r#"{"runs":[{"results":[{"ruleId":"T1","level":"error","locations":[
            {"physicalLocation":{"artifactLocation":{"uri":"a.test.ts"},"region":{"startLine":4}}},
            {"physicalLocation":{"artifactLocation":{"uri":"b.test.ts"},"region":{"startLine":7}},
             "properties":{"rule":"T2"}}]}]}]}"#;
        let findings = parse(text).expect("the SARIF to read");
        let read: Vec<(&str, &str, Option<u32>)> = findings
            .iter()
            .map(|finding| (finding.rule.as_str(), finding.path.as_str(), finding.line))
            .collect();
        assert_eq!(
            read,
            [("T1", "a.test.ts", Some(4)), ("T2", "b.test.ts", Some(7))]
        );
    }
}
