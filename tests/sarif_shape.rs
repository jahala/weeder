use serde_json::Value;

use weeder::core::catalogue::{self, Face};
use weeder::core::sarif::{render, Context, SARIF_VERSION, SCHEMA_URI};
use weeder::core::{Finding, Fix, Level, Message, Region, Suppression, SuppressionSource};

fn context() -> Context {
    Context::new("0.1.0").with_docs_base("file:///srv/weeder/")
}

fn json(findings: &[Finding], context: &Context) -> Value {
    serde_json::to_value(render(findings, context)).expect("a log should serialize")
}

fn finding(rule: &str, level: Level, path: &str, region: Option<Region>) -> Finding {
    Finding {
        rule: rule.to_string(),
        level,
        path: path.to_string(),
        region,
        message: Message {
            what: "a test case disappeared from a changed test file.".to_string(),
            why: "the suite still passes because it no longer asks the question.".to_string(),
            next: "restore the case, or record why it went with a reason.".to_string(),
        },
        fix: None,
        suppressed: None,
        tally: None,
        together: Vec::new(),
    }
}

fn region(start_line: u32, end_line: u32) -> Option<Region> {
    Some(Region {
        start_line,
        end_line,
    })
}

#[test]
fn log_holds_one_run_with_the_schema_uri_and_version() {
    let log = json(
        &[finding("T1", Level::Block, "tests/a.test.ts", region(4, 4))],
        &context(),
    );
    assert_eq!(log["$schema"], Value::from(SCHEMA_URI));
    assert_eq!(log["version"], Value::from(SARIF_VERSION));
    assert_eq!(
        log["runs"].as_array().expect("runs is an array").len(),
        1,
        "one run per invocation"
    );
    assert_eq!(
        log["runs"][0]["tool"]["driver"]["name"],
        Value::from("weeder")
    );
    assert_eq!(
        log["runs"][0]["tool"]["driver"]["version"],
        Value::from("0.1.0")
    );
}

#[test]
fn result_carries_its_rule_id_and_the_index_of_that_rule_in_the_tool_component() {
    let log = json(
        &[
            finding("S1", Level::Block, "src/parser.rs", region(40, 40)),
            finding("R2", Level::Warn, "src/parser.rs", region(9, 9)),
        ],
        &context(),
    );
    let rules = log["runs"][0]["tool"]["driver"]["rules"]
        .as_array()
        .expect("the driver lists rules")
        .clone();
    for (result, expected) in log["runs"][0]["results"]
        .as_array()
        .expect("results is an array")
        .iter()
        // The order law sorts by file, then line: R2 sits at line 9 and S1 at
        // line 40, whichever way round they were handed in.
        .zip(["R2", "S1"])
    {
        assert_eq!(result["ruleId"], Value::from(expected));
        let index = result["ruleIndex"]
            .as_u64()
            .expect("a catalogue rule has an index") as usize;
        assert_eq!(rules[index]["id"], Value::from(expected));
    }
}

#[test]
fn levels_map_block_to_error_warn_to_warning_and_a_suppressed_finding_to_note() {
    // The face sets a honoured suppression's level to Note; under --strict it
    // leaves the rule's level in place and the suppression still travels.
    let mut suppressed = finding("T3", Level::Note, "tests/a.test.ts", region(2, 2));
    suppressed.suppressed = Some(Suppression {
        rule: "T3".to_string(),
        reason: "the upstream suite is quarantined".to_string(),
        path: Some("tests/a.test.ts".to_string()),
        line: Some(1),
        source: SuppressionSource::InlineComment,
        original_level: Some(Level::Block),
    });
    let mut strict = suppressed.clone();
    strict.level = Level::Block;
    let findings = vec![
        finding("T1", Level::Block, "tests/a.test.ts", region(4, 4)),
        finding("T4", Level::Warn, "tests/a.test.ts", region(6, 6)),
        suppressed,
        strict,
    ];
    let log = json(&findings, &context());
    let results = log["runs"][0]["results"]
        .as_array()
        .expect("results is an array");
    let levels: Vec<&str> = results
        .iter()
        .map(|result| result["level"].as_str().expect("a result carries a level"))
        .collect();
    assert_eq!(
        levels,
        vec!["note", "error", "error", "warning"],
        "the order law reads line 2 first, the honoured suppression, then the same finding under --strict, and then lines 4 and 6"
    );
    let strict = results
        .iter()
        .find(|result| result["ruleId"] == "T3" && result["level"] == "error")
        .expect("the strict result is in the log");
    assert!(
        strict.get("suppressions").is_some(),
        "a finding reported at its own level under --strict still carries the suppression"
    );
}

#[test]
fn location_is_a_repo_relative_uri_with_a_region() {
    let log = json(
        &[finding("T1", Level::Block, "tests/a.test.ts", region(4, 9))],
        &context(),
    );
    let location = &log["runs"][0]["results"][0]["locations"][0]["physicalLocation"];
    assert_eq!(
        location["artifactLocation"]["uri"],
        Value::from("tests/a.test.ts")
    );
    assert_eq!(location["region"]["startLine"], Value::from(4));
    assert_eq!(location["region"]["endLine"], Value::from(9));

    let single = json(
        &[finding("T1", Level::Block, "tests/a.test.ts", region(4, 4))],
        &context(),
    );
    let region = &single["runs"][0]["results"][0]["locations"][0]["physicalLocation"]["region"];
    assert_eq!(region["startLine"], Value::from(4));
    assert!(
        region.get("endLine").is_none(),
        "a one-line finding carries startLine alone"
    );
}

#[test]
fn message_reads_what_then_why_then_next() {
    let one = finding("T1", Level::Block, "tests/a.test.ts", region(4, 4));
    let log = json(std::slice::from_ref(&one), &context());
    let text = log["runs"][0]["results"][0]["message"]["text"]
        .as_str()
        .expect("a result carries a message")
        .to_string();
    assert_eq!(
        text,
        format!(
            "{} {} {}",
            one.message.what, one.message.why, one.message.next
        )
    );
}

#[test]
fn a_mechanical_fix_becomes_a_fixes_entry_over_the_finding_s_region() {
    let mut replaced = finding("T3", Level::Block, "tests/a.test.ts", region(2, 2));
    replaced.fix = Some(Fix {
        description: "remove the skip marker.".to_string(),
        replacement: Some("it(\"parses\", () => {})".to_string()),
    });
    let mut removed = finding("G1", Level::Block, "src/parser.rs", region(88, 90));
    removed.fix = Some(Fix {
        description: "delete the conflict marker.".to_string(),
        replacement: None,
    });
    let plain = finding("T1", Level::Block, "tests/b.test.ts", region(1, 1));
    let log = json(&[replaced, removed, plain], &context());
    let results = log["runs"][0]["results"]
        .as_array()
        .expect("results is an array");

    // By file: src/parser.rs, then tests/a.test.ts, then tests/b.test.ts.
    let change = &results[1]["fixes"][0]["artifactChanges"][0];
    assert_eq!(
        results[1]["fixes"][0]["description"]["text"],
        Value::from("remove the skip marker.")
    );
    assert_eq!(
        change["artifactLocation"]["uri"],
        Value::from("tests/a.test.ts")
    );
    assert_eq!(
        change["replacements"][0]["deletedRegion"]["startLine"],
        Value::from(2)
    );
    assert_eq!(
        change["replacements"][0]["insertedContent"]["text"],
        Value::from("it(\"parses\", () => {})")
    );

    let removal = &results[0]["fixes"][0]["artifactChanges"][0]["replacements"][0];
    assert_eq!(removal["deletedRegion"]["startLine"], Value::from(88));
    assert_eq!(removal["deletedRegion"]["endLine"], Value::from(90));
    assert!(
        removal.get("insertedContent").is_none(),
        "a removal inserts nothing"
    );

    assert!(
        results[2].get("fixes").is_none(),
        "a finding with no mechanical fix carries no fixes entry"
    );
}

#[test]
fn a_suppressed_result_carries_the_reason_as_an_in_source_justification() {
    let mut suppressed = finding("T3", Level::Note, "tests/a.test.ts", region(2, 2));
    suppressed.suppressed = Some(Suppression {
        rule: "T3".to_string(),
        reason: "the upstream suite is quarantined until it is rewritten".to_string(),
        path: Some("tests/a.test.ts".to_string()),
        line: Some(1),
        source: SuppressionSource::CommitTrailer,
        original_level: Some(Level::Block),
    });
    let plain = finding("T1", Level::Block, "tests/b.test.ts", region(1, 1));
    let log = json(&[suppressed, plain], &context());
    let results = log["runs"][0]["results"]
        .as_array()
        .expect("results is an array");
    assert_eq!(
        results[0]["suppressions"][0]["kind"],
        Value::from("inSource")
    );
    assert_eq!(
        results[0]["suppressions"][0]["justification"],
        Value::from("the upstream suite is quarantined until it is rewritten")
    );
    assert!(
        results[1].get("suppressions").is_none(),
        "an unsuppressed result carries no suppressions"
    );
}

#[test]
fn tool_component_declares_only_the_rules_its_results_name_with_their_default_levels() {
    // An empty log declares nothing. A run through a pipe with nothing to say
    // is read by an agent, and the whole catalogue is several hundred lines of
    // it for no result at all (#66). `weeder rules` prints the catalogue.
    let empty = json(&[], &context());
    assert_eq!(
        empty["runs"][0]["tool"]["driver"]["rules"],
        Value::Array(Vec::new()),
        "a log with no results declares no rules"
    );

    // A suppressed result names its rule as surely as a reported one does.
    let mut suppressed = finding("T3", Level::Note, "tests/a.test.ts", region(2, 2));
    suppressed.suppressed = Some(Suppression {
        rule: "T3".to_string(),
        reason: "the upstream suite is quarantined until it is rewritten".to_string(),
        path: Some("tests/a.test.ts".to_string()),
        line: Some(2),
        source: SuppressionSource::CommitTrailer,
        original_level: Some(Level::Block),
    });
    let findings = vec![
        finding("R2", Level::Warn, "src/parser.rs", region(9, 9)),
        finding("S1", Level::Block, "src/parser.rs", region(40, 40)),
        finding("S1", Level::Block, "src/lexer.rs", region(3, 3)),
        finding("T1", Level::Block, "tests/b.test.ts", region(1, 1)),
        suppressed,
    ];
    let log = json(&findings, &context());
    let rules = log["runs"][0]["tool"]["driver"]["rules"]
        .as_array()
        .expect("the driver lists rules");

    let named: Vec<&str> = catalogue::rules()
        .iter()
        .map(|rule| rule.id)
        .filter(|id| findings.iter().any(|finding| finding.rule == *id))
        .collect();
    assert_eq!(
        rules
            .iter()
            .map(|rule| rule["id"].as_str().expect("a descriptor has an id"))
            .collect::<Vec<&str>>(),
        named,
        "each rule a result names, once, in catalogue order, and no other"
    );
    assert!(
        catalogue::rules()
            .iter()
            .any(|rule| rule.face == Face::Check && !named.contains(&rule.id)),
        "the catalogue holds rules this log leaves out, or the test proves nothing"
    );

    for rendered in rules {
        let rule = catalogue::rules()
            .iter()
            .find(|rule| rendered["id"] == rule.id)
            .expect("a declared rule is a catalogue rule");
        assert_eq!(
            rendered["shortDescription"]["text"],
            Value::from(rule.short_description)
        );
        assert_eq!(
            rendered["fullDescription"]["text"],
            Value::from(rule.full_description)
        );
        let expected = match rule.default_level {
            Level::Block => "error",
            Level::Warn => "warning",
            Level::Note => "note",
        };
        assert_eq!(
            rendered["defaultConfiguration"]["level"],
            Value::from(expected),
            "{} carries its default level",
            rule.id
        );
        assert_eq!(
            rendered["helpUri"],
            Value::from(format!("file:///srv/weeder/docs/rules.md#{}", rule.id))
        );
    }

    for result in log["runs"][0]["results"]
        .as_array()
        .expect("results is an array")
    {
        let index = result["ruleIndex"]
            .as_u64()
            .expect("a declared rule has an index") as usize;
        assert_eq!(
            rules[index]["id"], result["ruleId"],
            "ruleIndex points into the rules this log declares"
        );
    }
}

#[test]
fn the_invocation_reports_the_exit_code_and_the_reason_weeder_could_not_run() {
    let clean = json(&[], &context());
    assert_eq!(
        clean["runs"][0]["invocations"][0]["executionSuccessful"],
        Value::from(true)
    );
    assert_eq!(
        clean["runs"][0]["invocations"][0]["exitCode"],
        Value::from(0)
    );

    let blocked = json(
        &[finding("T1", Level::Block, "tests/a.test.ts", region(4, 4))],
        &context(),
    );
    assert_eq!(
        blocked["runs"][0]["invocations"][0]["exitCode"],
        Value::from(2)
    );

    let warned = json(
        &[finding("T4", Level::Warn, "tests/a.test.ts", region(4, 4))],
        &context(),
    );
    assert_eq!(
        warned["runs"][0]["invocations"][0]["exitCode"],
        Value::from(0)
    );

    let stopped = json(
        &[],
        &context().could_not_run("the diff names a path weeder cannot parse."),
    );
    let invocation = &stopped["runs"][0]["invocations"][0];
    assert_eq!(invocation["executionSuccessful"], Value::from(false));
    assert_eq!(invocation["exitCode"], Value::from(3));
    assert_eq!(
        invocation["toolExecutionNotifications"][0]["message"]["text"],
        Value::from("the diff names a path weeder cannot parse.")
    );
}
