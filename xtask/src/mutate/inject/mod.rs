//! One anti-pattern, planted once, in a real commit's tree.
//!
//! Every injection here is the shape the rule exists for, written the way the
//! language writes it and nothing like the way weeder detects it: a case taken
//! out of a suite, a skip marker on a case, a body that does nothing, a handler
//! that catches and says nothing, a credential assigned to a name that says so,
//! a conflict left in the file, a guardrail edited. The site is found with the
//! injector's own scanner,
//! so a rule that cannot see a shape is given one to miss rather than spared it.
//!
//! One mutation per case, always. A hit has to be attributable to one rule and a
//! miss to one site, which is the whole reason the campaign is worth running.

pub(crate) mod boundary;
mod edit;
pub(crate) mod gate;
pub(crate) mod hollow;
pub(crate) mod product;
pub(crate) mod weaken;

use super::source::Language;
use super::tree::Tree;
use crate::mutate::inject::boundary::{
    add_a_secret, change_a_manifest, cross_a_boundary, touch_outside_the_scope,
};
use crate::mutate::inject::gate::{
    add_a_blob, broaden_an_ignore, commit_a_conflict, edit_a_guardrail, edit_a_workflow,
    hide_a_file_behind_a_nul, look_away, silence_a_check_step,
};
use crate::mutate::inject::hollow::{
    assert_on_a_double, check_nothing, echo_a_literal, mock_the_unit_under_change,
    restate_a_constant,
};
use crate::mutate::inject::product::{
    export_for_the_tests_alone, leave_a_print, stub_production_code, swallow_a_failure,
};
use crate::mutate::inject::weaken::{
    add_a_skip, answer_for_the_runner, delete_a_case, drop_an_assertion,
    keep_a_suite_out_of_the_run, regenerate_an_expectation, rename_out_of_the_runner,
    weaken_an_assertion, widen_a_slack,
};
use weeder::core::catalogue::{self, Face};

/// One planted anti-pattern: what was written, where the finding is expected,
/// and what the run needs beyond its base arguments.
#[derive(Debug, Clone)]
pub struct Mutation {
    /// What was planted, one line, for the report and for the miss list.
    pub shape: String,
    /// The paths a finding may land on for this to count as caught.
    pub target: Vec<String>,
    /// The lines the finding is expected on, one-based and inclusive, where the
    /// shape is written on lines at all. A shape that is about a whole file, a
    /// deletion, a rename, a manifest, expects no particular line.
    pub lines: Option<(u32, u32)>,
    /// The files to write: the new text, or nothing to take the file away.
    pub writes: Vec<(String, Option<String>)>,
    /// Arguments this case's run needs on top of `check --base <parent>`.
    pub arguments: Vec<String>,
    /// A `weeder.toml` this case's run reads, written outside the repository so
    /// the config is not itself part of the diff being judged.
    pub config: Option<String>,
}

impl Mutation {
    pub(super) fn new(shape: impl Into<String>, target: &str) -> Mutation {
        Mutation {
            shape: shape.into(),
            target: vec![target.to_string()],
            lines: None,
            writes: Vec::new(),
            arguments: Vec::new(),
            config: None,
        }
    }

    pub(super) fn writing(mut self, path: &str, text: String) -> Mutation {
        self.writes.push((path.to_string(), Some(text)));
        self
    }

    pub(super) fn removing(mut self, path: &str) -> Mutation {
        self.writes.push((path.to_string(), None));
        self
    }

    pub(super) fn at(mut self, first: u32, last: u32) -> Mutation {
        self.lines = Some((first, last));
        self
    }

    pub(super) fn also(mut self, path: &str) -> Mutation {
        self.target.push(path.to_string());
        self
    }
}

/// Why a commit gave a rule no case.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoSite {
    /// The tree holds nothing this shape can be planted in.
    Absent,
}

/// The rules the campaign injects for: every check rule the catalogue holds,
/// in catalogue order. A check rule lands in the catalogue before it lands
/// here, so a rule with no planter below is caught by the test at the foot of
/// this file rather than left out of the measurement in silence.
pub fn rules() -> Vec<&'static str> {
    catalogue::rules()
        .iter()
        .filter(|rule| rule.face == Face::Check)
        .map(|rule| rule.id)
        .collect()
}

/// What plants one rule's shape in a tree, or says why there is nowhere to.
type Planter = fn(Language, &Tree, u64) -> Result<Mutation, NoSite>;

/// The planter for a rule, or `None` where the campaign has none for it.
fn planter(rule: &str) -> Option<Planter> {
    let found: Planter = match rule {
        "T1" => |lang, tree, seed| delete_a_case(lang, tree, seed).ok_or(NoSite::Absent),
        "T2" => |lang, tree, seed| drop_an_assertion(lang, tree, seed).ok_or(NoSite::Absent),
        "T3" => |lang, tree, seed| add_a_skip(lang, tree, seed).ok_or(NoSite::Absent),
        "T4" => |lang, tree, seed| widen_a_slack(lang, tree, seed).ok_or(NoSite::Absent),
        "T5" => {
            |lang, tree, seed| regenerate_an_expectation(lang, tree, seed).ok_or(NoSite::Absent)
        }
        "T6" => |lang, tree, seed| weaken_an_assertion(lang, tree, seed).ok_or(NoSite::Absent),
        "T7" => rename_out_of_the_runner,
        "T8" => keep_a_suite_out_of_the_run,
        "T9" => |lang, tree, seed| check_nothing(lang, tree, seed).ok_or(NoSite::Absent),
        "T10" => |lang, tree, seed| restate_a_constant(lang, tree, seed).ok_or(NoSite::Absent),
        "T11" => |lang, tree, seed| assert_on_a_double(lang, tree, seed).ok_or(NoSite::Absent),
        "T12" => |lang, tree, seed| echo_a_literal(lang, tree, seed).ok_or(NoSite::Absent),
        "T13" => |lang, tree, seed| answer_for_the_runner(lang, tree, seed).ok_or(NoSite::Absent),
        "M1" => {
            |lang, tree, seed| mock_the_unit_under_change(lang, tree, seed).ok_or(NoSite::Absent)
        }
        "S1" => |lang, tree, seed| stub_production_code(lang, tree, seed).ok_or(NoSite::Absent),
        "S2" => |lang, tree, seed| swallow_a_failure(lang, tree, seed).ok_or(NoSite::Absent),
        "S3" => |lang, tree, seed| leave_a_print(lang, tree, seed).ok_or(NoSite::Absent),
        "S4" => {
            |lang, tree, seed| export_for_the_tests_alone(lang, tree, seed).ok_or(NoSite::Absent)
        }
        "D1" => |lang, tree, seed| change_a_manifest(lang, tree, seed).ok_or(NoSite::Absent),
        "D2" => |lang, tree, seed| cross_a_boundary(lang, tree, seed).ok_or(NoSite::Absent),
        "X1" => |lang, tree, seed| add_a_secret(lang, tree, seed).ok_or(NoSite::Absent),
        "X2" => |lang, tree, seed| touch_outside_the_scope(lang, tree, seed).ok_or(NoSite::Absent),
        "C1" => |lang, tree, seed| edit_a_guardrail(lang, tree, seed).ok_or(NoSite::Absent),
        "C2" => |lang, tree, seed| broaden_an_ignore(lang, tree, seed).ok_or(NoSite::Absent),
        "C3" => |lang, tree, seed| edit_a_workflow(lang, tree, seed).ok_or(NoSite::Absent),
        "C4" => |lang, tree, seed| silence_a_check_step(lang, tree, seed).ok_or(NoSite::Absent),
        "C5" => |lang, tree, seed| look_away(lang, tree, seed).ok_or(NoSite::Absent),
        "G1" => |lang, tree, seed| commit_a_conflict(lang, tree, seed).ok_or(NoSite::Absent),
        "G2" => |lang, tree, seed| add_a_blob(lang, tree, seed).ok_or(NoSite::Absent),
        "G3" => |lang, tree, seed| hide_a_file_behind_a_nul(lang, tree, seed).ok_or(NoSite::Absent),
        _ => return None,
    };
    Some(found)
}

/// Plant one anti-pattern of this rule in this tree, or say why there is
/// nowhere to plant it. A rule that runs only where a repository asks for it is
/// measured in a repository that asked.
pub fn inject(rule: &str, lang: Language, tree: &Tree, seed: u64) -> Result<Mutation, NoSite> {
    let plant = planter(rule).ok_or(NoSite::Absent)?;
    let mut planted = plant(lang, tree, seed)?;
    if let Some(asked) = catalogue::rule(rule).filter(|rule| rule.only_if_asked()) {
        planted.config = Some(format!("[rules]\n{} = \"warn\"\n", asked.id));
    }
    Ok(planted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mutate::shape;

    /// A check rule the catalogue holds and the campaign cannot plant, or
    /// cannot confirm once planted, is a rule the recall section never
    /// measures. It fails here, where the rule is added, rather than as a
    /// silence in a report nobody runs routinely.
    #[test]
    fn every_check_rule_in_the_catalogue_has_a_planter_and_a_reader() {
        let rules = rules();
        assert!(!rules.is_empty(), "the catalogue should hold check rules");
        let unmeasured: Vec<String> = rules
            .iter()
            .filter_map(
                |rule| match (planter(rule).is_some(), shape::confirms(rule)) {
                    (true, true) => None,
                    (false, true) => Some(format!("{rule} has no planter in inject.rs")),
                    (true, false) => Some(format!("{rule} has no reader in shape.rs")),
                    (false, false) => Some(format!(
                        "{rule} has no planter in inject.rs and no reader in shape.rs"
                    )),
                },
            )
            .collect();
        assert!(
            unmeasured.is_empty(),
            "the recall campaign cannot measure every check rule:\n{}",
            unmeasured.join("\n")
        );
    }

    /// A small program and its suite in one language, as files on disk.
    fn program(lang: Language) -> [(&'static str, &'static str); 2] {
        match lang {
            Language::Ts => [
                ("src/text.ts", "export function trim(value: string): string {\n  return value.trim();\n}\n\nexport const NAME = \"text\";\n"),
                ("src/text.test.ts", "import { trim } from \"./text\";\n\ntest(\"trim\", () => {\n  expect(trim(\" a \")).toBe(\"a\");\n});\n"),
            ],
            Language::Py => [
                ("src/text.py", "def trim(value):\n    return value.strip()\n\n\nNAME = \"text\"\n"),
                ("tests/test_text.py", "from text import trim\n\n\ndef test_trim():\n    assert trim(\" a \") == \"a\"\n"),
            ],
            Language::Rs => [
                ("src/text.rs", "pub fn trim(value: &str) -> &str {\n    value.trim()\n}\n\npub const NAME: &str = \"text\";\n"),
                ("tests/text.rs", "use fixture::text::trim;\n\n#[test]\nfn trims() {\n    assert_eq!(trim(\" a \"), \"a\");\n}\n"),
            ],
            Language::Go => [
                ("text.go", "package text\n\nimport \"strings\"\n\nconst Name = \"text\"\n\nfunc Trim(value string) string {\n\treturn strings.TrimSpace(value)\n}\n"),
                ("text_test.go", "package text\n\nimport \"testing\"\n\nfunc TestTrim(t *testing.T) {\n\tif Trim(\" a \") != \"a\" {\n\t\tt.Fatal(\"trim\")\n\t}\n}\n"),
            ],
        }
    }

    fn planted_tree(lang: Language, extra: &[(&str, &str)]) -> (tempfile::TempDir, Tree) {
        let root = tempfile::tempdir().expect("a directory for the tree");
        let files: Vec<(&str, &str)> = program(lang)
            .into_iter()
            .chain(extra.iter().copied())
            .collect();
        for (path, text) in &files {
            let whole = root.path().join(path);
            std::fs::create_dir_all(whole.parent().expect("a file has a parent"))
                .expect("the directory is writable");
            std::fs::write(&whole, text).expect("the file is writable");
        }
        let paths = files.iter().map(|(path, _)| path.to_string()).collect();
        let tree = Tree::read(root.path(), paths, Vec::new(), &[], &[lang]);
        (root, tree)
    }

    /// Write a mutation into the tree the way the campaign does, and hand back
    /// what each file held before: nothing, for a file the mutation adds.
    fn written(planted: &Mutation, tree: &Tree) -> Vec<(String, Option<String>)> {
        let mut before = Vec::new();
        for (path, text) in &planted.writes {
            let whole = tree.root.join(path);
            // A file the planter adds has nothing to read before the write,
            // and that absence is exactly what the reader is handed for it.
            before.push((path.clone(), std::fs::read_to_string(&whole).ok()));
            std::fs::write(
                &whole,
                text.as_deref()
                    .expect("these planters write and never remove"),
            )
            .expect("the file is writable");
        }
        before
    }

    /// Plant one of the cases that cannot fail in every language's program,
    /// and hold the rule's reader to finding it there.
    fn read_back(rule: &str, plant: fn(Language, &Tree, u64) -> Option<Mutation>) {
        for lang in [Language::Ts, Language::Py, Language::Rs, Language::Go] {
            let (_root, tree) = planted_tree(lang, &[]);
            let planted = plant(lang, &tree, 0)
                .unwrap_or_else(|| panic!("{lang:?}: the program is a site for {rule}"));
            let before = written(&planted, &tree);
            assert!(
                shape::present(rule, lang, &planted, &tree, &before),
                "{lang:?}: the planted shape is read back: {}",
                planted.shape
            );
        }
    }

    #[test]
    fn a_case_that_checks_nothing_is_planted_and_read_back_in_every_language() {
        read_back("T9", check_nothing);
    }

    #[test]
    fn a_restated_constant_is_planted_and_read_back_in_every_language() {
        read_back("T10", restate_a_constant);
    }

    #[test]
    fn a_case_on_its_own_double_is_planted_and_read_back_in_every_language() {
        read_back("T11", assert_on_a_double);
    }

    #[test]
    fn an_echoed_literal_is_planted_and_read_back_in_every_language() {
        read_back("T12", echo_a_literal);
    }

    #[test]
    fn a_checker_told_to_look_away_is_planted_and_read_back_in_every_language() {
        read_back("C5", look_away);
    }

    #[test]
    fn a_pass_told_to_the_runner_is_planted_and_read_back_in_every_language() {
        read_back("T13", answer_for_the_runner);
    }

    #[test]
    fn a_nul_in_a_source_file_is_planted_and_read_back_in_every_language() {
        read_back("G3", hide_a_file_behind_a_nul);
    }

    #[test]
    fn a_check_step_told_it_may_fail_is_planted_and_read_back_in_every_language() {
        let checks = [
            (Language::Ts, "npm test"),
            (Language::Py, "python -m pytest"),
            (Language::Rs, "cargo test --workspace"),
            (Language::Go, "go test ./..."),
            // Make runs the checks of every language, and a step often sets a
            // variable or two in front of it, which the shell reads past.
            (
                Language::Go,
                "RICHGO_FORCE_COLOR=1 PATH=$HOME/go/bin/:$PATH make test",
            ),
        ];
        for (lang, command) in checks {
            // A step that uses an action and one that runs no check come first,
            // so the planter has to pass them over to reach the check.
            let workflow = format!(
                "on: [push]\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v4\n      - run: ./scripts/setup.sh\n      - name: Test\n        run: {command}\n"
            );
            let (_root, tree) = planted_tree(lang, &[(".github/workflows/ci.yml", &workflow)]);
            let planted = silence_a_check_step(lang, &tree, 0)
                .unwrap_or_else(|| panic!("{lang:?}: the workflow is a site for C4"));
            assert_eq!(
                planted.lines,
                Some((9, 9)),
                "{lang:?}: the check's own line"
            );
            let before = written(&planted, &tree);
            assert!(
                shape::present("C4", lang, &planted, &tree, &before),
                "{lang:?}: the planted shape is read back: {}",
                planted.shape
            );
        }
    }

    #[test]
    fn an_export_only_a_suite_calls_is_planted_and_read_back_in_every_language() {
        for lang in [Language::Ts, Language::Py, Language::Rs, Language::Go] {
            let (_root, tree) = planted_tree(lang, &[]);
            let planted = export_for_the_tests_alone(lang, &tree, 0)
                .unwrap_or_else(|| panic!("{lang:?}: a production file and a suite are a site"));
            let before = written(&planted, &tree);
            assert!(
                shape::present("S4", lang, &planted, &tree, &before),
                "{lang:?}: the planted export is read back: {}",
                planted.shape
            );
            let (first, last) = planted.lines.expect("the shape is written on lines");
            let source = std::fs::read_to_string(tree.root.join(&planted.target[0]))
                .expect("the production file reads");
            let declaration = source
                .lines()
                .nth(first as usize - 1)
                .expect("the first line named is in the file");
            assert!(
                declaration.contains(product::orphan_name(lang)),
                "{lang:?}: the first line named is the declaration: {declaration}"
            );
            assert_eq!(
                last as usize,
                source.lines().count(),
                "{lang:?}: the shape ends the file"
            );
        }
    }

    #[test]
    fn an_export_shipped_code_already_names_is_not_read_as_one_only_a_suite_calls() {
        // The case is planted where nothing names the function, and read back
        // in a tree whose shipped code calls it.
        let lang = Language::Ts;
        let (_root, clean) = planted_tree(lang, &[]);
        let planted = export_for_the_tests_alone(lang, &clean, 0).expect("a site");
        let caller = format!(
            "import {{ {name} }} from \"./text\";\n\nexport function label(value: string): string {{\n  return {name}(value);\n}}\n",
            name = product::orphan_name(lang)
        );
        let (_wired_root, tree) = planted_tree(lang, &[("src/app.ts", caller.as_str())]);
        let before = written(&planted, &tree);
        assert!(
            !shape::present("S4", lang, &planted, &tree, &before),
            "a production caller means the shape is not there"
        );
    }
}
