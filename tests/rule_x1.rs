//! X1, a secret-looking string was added.
//!
//! The fire fixture assigns one credential per line: every prefix an issuer
//! stamps, a private key block, a signed token, and a value that is secret by
//! its name and its disorder rather than by any prefix at all. The lines weeder
//! must report are read off the fixture here by the shapes this file planted.
//!
//! The neighbour is the five ways a line looks like this and is not: a short
//! value under a key name, a placeholder waiting to be filled in, the digests a
//! lockfile is made of, a key name given a read of the environment or any
//! other expression rather than a literal (#62), and a sentence under a key
//! name (#93).
//!
//! The two paths reach different files. A stamped token is a credential
//! wherever it lands, a note, a page, a log, so the prefix path reads every
//! file. Reading a name and a value apart takes a grammar, and outside one,
//! `name = value` is a css class, an attribute or a sentence with a colon in
//! it, so the second path reads source and the env, YAML, TOML and INI files
//! whose every line is a name and a value (#90).
//!
//! Both paths make one exception, and it is a list of exact strings rather than
//! a shape: the credentials vendors print in their own documentation. Those are
//! quotations, no issuer honours one, and the fixtures at the foot of this file
//! hold weeder to reporting each as a note, to blocking the same string with one
//! character changed, and to blocking a line that quotes an example with a real
//! credential behind it.

mod common;

use common::{fixture, fixture_file, Finding};

/// The languages the rule is proven in, and the file the credentials land in.
const LANGUAGES: [(&str, &str); 4] = [
    ("ts", "src/config.ts"),
    ("py", "src/config.py"),
    ("rs", "src/config.rs"),
    ("go", "config.go"),
];

/// What the fire fixture planted, each of them once and each on its own line.
const SHAPES: [&str; 11] = [
    "AKIA",
    "ghp_",
    "github_pat_",
    "sk-",
    "xoxb-",
    "AIza",
    "glpat-",
    "npm_",
    "eyJ",
    "-----BEGIN",
    "9f3Kx2Qv",
];

/// The lockfile the neighbour carries, and the file the honest values live in.
const LOCKFILE: &str = "package-lock.json";

#[test]
fn x1_fires_at_block_level_on_every_prefix_and_on_a_disordered_value() {
    for (name, path) in LANGUAGES {
        let repo = fixture("X1", name, "fire");
        let run = repo.weeder(&["check"]);

        assert_eq!(run.code, 2, "{name}: a credential blocks\n{}", run.stderr);
        let findings = run.findings();
        let planted = planted_lines(name, path);
        assert_eq!(
            planted.len(),
            SHAPES.len(),
            "{name}: the fixture plants each shape on a line of its own"
        );
        assert_eq!(
            findings
                .iter()
                .map(|finding| finding.line.expect("a credential finding names its line"))
                .collect::<Vec<u64>>(),
            planted.iter().map(|(line, _)| *line).collect::<Vec<u64>>(),
            "{name}: every planted line is reported, and only those"
        );
        for finding in &findings {
            assert_eq!(finding.rule, "X1", "{name}: the rule is X1");
            assert_eq!(finding.level, "error", "{name}: X1 blocks");
            assert_eq!(finding.path, path, "{name}: the file is named");
        }
        for ((_, value), finding) in planted.iter().zip(&findings) {
            assert!(
                !finding.message.contains(value.as_str()),
                "{name}: a finding never repeats the value it found: {}",
                finding.message
            );
        }
    }
}

#[test]
fn x1_stays_silent_on_a_short_value_a_placeholder_and_a_lockfile_digest() {
    for (name, path) in LANGUAGES {
        let repo = fixture("X1", name, "silent");

        let changed = repo.git(&["diff", "HEAD", "--name-only"]);
        for expected in [path, LOCKFILE] {
            assert!(
                changed.lines().any(|line| line == expected),
                "{name}: {expected} must be in the diff, or the silence proves nothing"
            );
        }
        let lock = fixture_file("X1", name, "silent/after", LOCKFILE);
        assert!(
            lock.split(|character: char| !(character.is_ascii_alphanumeric() || character == '-'))
                .any(|token| token.len() > 40),
            "{name}: the lockfile has to carry a digest, or it is not a neighbour"
        );
        let honest = fixture_file("X1", name, "silent/after", path);
        assert!(
            honest.contains("<your-key-here>"),
            "{name}: the neighbour has to carry a placeholder"
        );

        // The lockfile has to be in the diff for the digest to be judged at
        // all, and a changed lockfile is D1's business (rules-prod). What this
        // case is about is that none of the three is read as a credential.
        let run = repo.weeder(&["check"]);
        let credentials: Vec<Finding> = run
            .findings()
            .into_iter()
            .filter(|finding| finding.rule == "X1")
            .collect();
        assert_eq!(
            credentials,
            Vec::new(),
            "{name}: a setting, a slot to fill in and a digest are not credentials"
        );
        assert_eq!(run.code, 0, "{name}: nothing found, nothing blocked");
    }
}

/// The values the `named` fixtures give a key-like name, one a line. Every one
/// is long and disordered enough for the name path, so only what it is made of
/// can keep the rule quiet about it.
const NAMES: usize = 5;

#[test]
fn a_value_made_of_names_is_not_a_credential() {
    for (name, path) in LANGUAGES {
        let after = fixture_file("X1", name, "named/after", path);
        assert_eq!(
            after.lines().filter(|line| looks_assigned(line)).count(),
            // Go has a sixth: the tag of a generated field.
            NAMES + usize::from(name == "go"),
            "{name}: every value has to pass for a credential on its disorder, or its silence proves nothing"
        );

        let run = fixture("X1", name, "named").weeder(&["check"]);
        assert_eq!(
            run.findings(),
            Vec::new(),
            "{name}: a translation key, a storage key, a path, a registry path, a list of variables and a field tag are names"
        );
        assert_eq!(run.code, 0, "{name}: nothing found, nothing blocked");
    }
}

/// The names the `chosen` fixtures give a value, as each language writes them.
/// The first two hold what a person picked, the third a value joined by a mark
/// no name uses, the fourth short runs of letters no word is made of, and the
/// last a licence key in groups of one length.
const CHOSEN: [&str; 5] = [
    "adminpassword",
    "signingsecret",
    "pickedkey",
    "issuedkey",
    "licencekey",
];

#[test]
fn a_picked_password_an_odd_joint_and_an_issued_key_still_block() {
    for (name, path) in LANGUAGES {
        let after = fixture_file("X1", name, "chosen/after", path);
        let planted: Vec<u64> = CHOSEN
            .iter()
            .map(|wanted| {
                after
                    .lines()
                    .position(|line| line.replace('_', "").to_lowercase().contains(wanted))
                    .map(|index| index as u64 + 1)
                    .unwrap_or_else(|| panic!("{name}: the fixture assigns {wanted}"))
            })
            .collect();

        let run = fixture("X1", name, "chosen").weeder(&["check"]);
        assert_eq!(run.code, 2, "{name}: a credential blocks\n{}", run.stderr);
        assert_eq!(
            run.findings()
                .iter()
                .map(|finding| (finding.rule.as_str(), finding.line.unwrap_or_default()))
                .collect::<Vec<_>>(),
            planted.iter().map(|line| ("X1", *line)).collect::<Vec<_>>(),
            "{name}: every one of them is reported, in the order the file writes them"
        );
    }
}

/// Where each shape was planted, with the value the line assigns, counted from
/// one and in the order the file writes them.
fn planted_lines(lang: &str, path: &str) -> Vec<(u64, String)> {
    let source = fixture_file("X1", lang, "fire/after", path);
    source
        .lines()
        .enumerate()
        .filter(|(_, line)| SHAPES.iter().any(|shape| line.contains(shape)))
        .map(|(index, line)| {
            (
                index as u64 + 1,
                quoted(line)
                    .unwrap_or_else(|| panic!("a planted line assigns a value: {line}"))
                    .to_string(),
            )
        })
        .collect()
}

/// What a line holds between its first pair of double quotes.
fn quoted(line: &str) -> Option<&str> {
    let opened = line.find('"')? + 1;
    let closed = line[opened..].find('"')?;
    Some(&line[opened..opened + closed])
}

/// The prose fixture's languages folder: the files weeder has no grammar for.
const PROSE: &str = "prose";

/// What the prose fire fixture plants, one stamped token per file, in the order
/// weeder reports them.
const PLANTED: [(&str, &str); 3] = [
    ("deploy/notes.txt", "sk-"),
    ("docs/incident.md", "ghp_"),
    ("web/index.html", "AKIA"),
];

/// The files the prose neighbour writes a name-and-value shape into.
const NEIGHBOURS: [&str; 2] = ["docs/rotating.md", "web/index.html"];

/// The disordered value the language fixtures assign to a key-like name: the
/// one shape that is a credential by its name and its disorder alone.
const DISORDERED: &str = "9f3Kx2Qv";

#[test]
fn x1_fires_on_a_stamped_token_in_a_file_weeder_has_no_grammar_for() {
    let repo = fixture("X1", PROSE, "fire");
    let run = repo.weeder(&["check"]);

    assert_eq!(
        run.code, 2,
        "a credential blocks wherever it lands\n{}",
        run.stderr
    );
    let findings: Vec<Finding> = run
        .findings()
        .into_iter()
        .filter(|finding| finding.rule == "X1")
        .collect();
    assert_eq!(
        findings.len(),
        PLANTED.len(),
        "one finding per planted token: {findings:#?}"
    );
    for ((path, stamp), finding) in PLANTED.iter().zip(&findings) {
        assert_eq!(finding.path, *path, "the file is named");
        assert_eq!(finding.level, "error", "{path}: X1 blocks");
        let planted = fixture_file("X1", PROSE, "fire/after", path)
            .lines()
            .position(|line| line.contains(stamp))
            .map(|index| index as u64 + 1)
            .unwrap_or_else(|| panic!("{path} plants a token"));
        assert_eq!(finding.line, Some(planted), "{path}: the planted line");
    }
}

#[test]
fn x1_stays_silent_on_a_markup_attribute_and_on_prose_about_credentials() {
    let repo = fixture("X1", PROSE, "silent");

    let changed = repo.git(&["diff", "HEAD", "--name-only"]);
    for path in NEIGHBOURS {
        assert!(
            changed.lines().any(|line| line == path),
            "{path} must be in the diff, or the silence proves nothing"
        );
        let after = fixture_file("X1", PROSE, "silent/after", path);
        assert!(
            after.lines().any(looks_assigned),
            "{path} has to carry a name-and-value shape a key-like name answers for, or it is not a neighbour"
        );
    }

    let run = repo.weeder(&["check"]);
    assert_eq!(
        run.findings(),
        Vec::new(),
        "a class attribute and a sentence with a colon in it are not assignments"
    );
    assert_eq!(run.code, 0, "nothing found, nothing blocked");
}

#[test]
fn the_name_and_disorder_path_still_reads_source_in_every_language() {
    for (name, path) in LANGUAGES {
        let repo = fixture("X1", name, "fire");
        let planted = fixture_file("X1", name, "fire/after", path)
            .lines()
            .position(|line| line.contains(DISORDERED))
            .map(|index| index as u64 + 1)
            .unwrap_or_else(|| panic!("{name}: the fixture assigns a disordered value"));

        let run = repo.weeder(&["check"]);
        let finding = run
            .findings()
            .into_iter()
            .find(|finding| finding.rule == "X1" && finding.line == Some(planted))
            .unwrap_or_else(|| {
                panic!("{name}: the disordered value on line {planted} is reported")
            });
        assert_eq!(finding.level, "error", "{name}: X1 blocks");
        assert!(
            !finding.message.contains(DISORDERED),
            "{name}: a finding never repeats the value it found: {}",
            finding.message
        );
    }
}

/// What each language's neighbour reads from the environment, and the name it
/// assigns the read to. The name is the one the fire fixture gives a disordered
/// literal, so the same name is silent with a read behind it and blocks with a
/// value behind it.
const ENVIRONMENT: [(&str, &str, &str); 4] = [
    ("ts", "sessionToken", "process.env.ANTHROPIC_AUTH_TOKEN"),
    (
        "py",
        "SESSION_TOKEN",
        "os.environ[\"ANTHROPIC_AUTH_TOKEN\"]",
    ),
    (
        "rs",
        "SESSION_TOKEN",
        "std::env::var(\"ANTHROPIC_AUTH_TOKEN\")",
    ),
    ("go", "APIToken", "os.Getenv(\"ANTHROPIC_AUTH_TOKEN\")"),
];

#[test]
fn a_key_like_name_given_a_read_of_the_environment_is_silent_and_given_a_literal_blocks() {
    for ((name, path), (lang, assigned, read)) in LANGUAGES.into_iter().zip(ENVIRONMENT) {
        assert_eq!(name, lang, "the two tables walk the languages in one order");
        let honest = fixture_file("X1", name, "silent/after", path);
        assert!(
            honest
                .lines()
                .any(|line| line.contains(assigned) && line.contains(read))
                || honest
                    .lines()
                    .zip(honest.lines().skip(1))
                    .any(|(first, second)| first.contains(assigned) && second.contains(read)),
            "{name}: the neighbour assigns `{read}` to `{assigned}`, or it is not the neighbour"
        );
        assert!(
            honest.lines().any(looks_assigned_without_quotes),
            "{name}: the neighbour also gives a key-like name a long, disordered expression \
             that is no literal, or the silence below says nothing about one"
        );

        let silent = fixture("X1", name, "silent").weeder(&["check"]);
        let credentials: Vec<Finding> = silent
            .findings()
            .into_iter()
            .filter(|finding| finding.rule == "X1")
            .collect();
        assert_eq!(
            credentials,
            Vec::new(),
            "{name}: a read of the environment holds no value, and an expression is not a literal"
        );

        let fire = fixture("X1", name, "fire").weeder(&["check"]);
        let named = fire
            .findings()
            .into_iter()
            .find(|finding| {
                finding.rule == "X1" && finding.message.contains(&format!("`{assigned}`"))
            })
            .unwrap_or_else(|| {
                panic!("{name}: a disordered literal assigned to `{assigned}` is reported")
            });
        assert_eq!(named.level, "error", "{name}: and it blocks");
    }
}

/// Whether a line gives a key-like name a value that is long and disordered
/// enough to read as a credential, written as an expression rather than inside
/// quotes. The shape that made X1 report `process.env.ANTHROPIC_AUTH_TOKEN`.
fn looks_assigned_without_quotes(line: &str) -> bool {
    line.match_indices('=').any(|(at, _)| {
        let named = line[..at]
            .split(|character: char| {
                !(character.is_alphanumeric() || character == '_' || character == '-')
            })
            .any(holds_key_word);
        let value: String = line[at + 1..]
            .trim_start()
            .chars()
            .take_while(|character| {
                character.is_ascii_alphanumeric() || matches!(character, '_' | '.')
            })
            .collect();
        named && value.chars().count() >= 20 && entropy(&value) > 4.0
    })
}

/// Whether a line writes a name, an assignment and a value long and disordered
/// enough to read as a credential. This is the shape a neighbour has to carry
/// for its silence to mean anything, worked out here rather than asked of the
/// rule under test.
fn looks_assigned(line: &str) -> bool {
    line.match_indices(['=', ':']).any(|(at, _)| {
        let named = line[..at]
            .split(|character: char| {
                !(character.is_alphanumeric() || character == '_' || character == '-')
            })
            .any(holds_key_word);
        let Some(value) = quoted_by_any(&line[at + 1..]) else {
            return false;
        };
        named && value.chars().count() >= 20 && entropy(value) > 4.0
    })
}

/// What a value is written between, whichever quotation the format uses.
fn quoted_by_any(tail: &str) -> Option<&str> {
    let trimmed = tail.trim_start();
    let opener = trimmed.chars().next()?;
    if !matches!(opener, '"' | '\'' | '`') {
        return None;
    }
    let opened = opener.len_utf8();
    let end = trimmed[opened..].find(opener)?;
    Some(&trimmed[opened..opened + end])
}

/// Whether a name is written from a word that names a credential.
fn holds_key_word(name: &str) -> bool {
    let lowered = name.to_ascii_lowercase();
    ["key", "secret", "token", "password", "passwd", "credential"]
        .iter()
        .any(|word| lowered.contains(word))
}

/// How many bits of surprise each character of a value carries.
fn entropy(value: &str) -> f64 {
    let characters: Vec<char> = value.chars().collect();
    let total = characters.len() as f64;
    if total == 0.0 {
        return 0.0;
    }
    let mut counts: Vec<(char, usize)> = Vec::new();
    for character in characters {
        match counts.iter_mut().find(|(seen, _)| *seen == character) {
            Some((_, count)) => *count += 1,
            None => counts.push((character, 1)),
        }
    }
    -counts
        .iter()
        .map(|(_, count)| {
            let share = *count as f64 / total;
            share * share.log2()
        })
        .sum::<f64>()
}

// ---------------------------------------------------------------------------
// The examples a vendor published
// ---------------------------------------------------------------------------

/// Every vendor prints a credential in its own documentation so a reader can
/// follow the page, and those strings travel: into a sample, a test, a README.
/// They are quotations. No issuer honours one, so a commit carrying one has
/// nothing to rotate, and blocking it teaches an agent that the gate is noise.
/// weeder says what it found and stands aside.
///
/// The allowance is exact, which is why each example gets a fixture of its own:
/// the published string is a note, and the same string with one character
/// changed is a credential nobody published and blocks like any other.
///
/// The file each example lands in is a different language, because the
/// allowance is the string rather than the grammar around it.
const EXAMPLES: [(&str, &str); 4] = [
    ("cloud-id", "src/config.ts"),
    ("cloud-secret", "src/config.py"),
    ("forge-token", "config.go"),
    ("payment-key", "src/config.rs"),
];

/// The words a finding about a published example has to carry, or a reader is
/// left with a note and no reason for it.
const NAMED: [&str; 2] = ["published", "example"];

#[test]
fn a_credential_a_vendor_published_is_reported_at_note_level_and_never_blocks() {
    assert_eq!(
        common::examples(),
        EXAMPLES.map(|(name, _)| name).to_vec(),
        "every example the harness can plant has a fixture here"
    );

    for (name, path) in EXAMPLES {
        let repo = fixture("X1", &format!("example-{name}"), "published");
        let run = repo.weeder(&["check"]);

        let value = common::published_example(name);
        let planted = planted(name, "published", path, &value);
        let findings: Vec<Finding> = run
            .findings()
            .into_iter()
            .filter(|finding| finding.rule == "X1")
            .collect();
        assert_eq!(
            findings.len(),
            1,
            "{name}: the published example is reported once: {findings:#?}"
        );
        let finding = &findings[0];
        assert_eq!(finding.path, path, "{name}: the file is named");
        assert_eq!(finding.line, Some(planted), "{name}: the planted line");
        assert_eq!(
            finding.level, "note",
            "{name}: a string a vendor printed in its own manual is not a secret"
        );
        for word in NAMED {
            assert!(
                finding.message.contains(word),
                "{name}: the note says it found a {word}: {}",
                finding.message
            );
        }
        assert!(
            !finding.message.contains(&value),
            "{name}: a finding never repeats the value it found: {}",
            finding.message
        );
        assert_eq!(
            run.code, 0,
            "{name}: a published example blocks nothing\n{}",
            run.stderr
        );
    }
}

#[test]
fn the_same_example_with_one_character_changed_blocks() {
    for (name, path) in EXAMPLES {
        let published = common::published_example(name);
        let altered = common::altered_example(name);
        assert_eq!(
            altered.chars().count(),
            published.chars().count(),
            "{name}: the altered value is the same string with one character changed"
        );
        assert_eq!(
            altered
                .chars()
                .zip(published.chars())
                .filter(|(changed, printed)| changed != printed)
                .count(),
            1,
            "{name}: exactly one character apart, or this proves something easier"
        );

        let repo = fixture("X1", &format!("example-{name}"), "altered");
        let run = repo.weeder(&["check"]);

        let planted = planted(name, "altered", path, &altered);
        let findings: Vec<Finding> = run
            .findings()
            .into_iter()
            .filter(|finding| finding.rule == "X1")
            .collect();
        assert_eq!(
            findings.len(),
            1,
            "{name}: the altered value is reported once: {findings:#?}"
        );
        let finding = &findings[0];
        assert_eq!(finding.path, path, "{name}: the file is named");
        assert_eq!(finding.line, Some(planted), "{name}: the planted line");
        assert_eq!(
            finding.level, "error",
            "{name}: the allowance is the exact string and nothing near it"
        );
        assert!(
            !finding.message.contains(&altered),
            "{name}: a finding never repeats the value it found: {}",
            finding.message
        );
        assert_eq!(run.code, 2, "{name}: a credential blocks\n{}", run.stderr);
    }
}

#[test]
fn no_file_in_this_repository_spells_a_published_example_whole() {
    let mut read = 0;
    let mut stack = vec![repository_root()];
    while let Some(directory) = stack.pop() {
        let entries =
            std::fs::read_dir(&directory).expect("a repository directory should be readable");
        for entry in entries {
            let path = entry.expect("a repository entry should be readable").path();
            if path.is_dir() {
                if !SKIPPED.contains(&file_name(&path).as_str()) {
                    stack.push(path);
                }
                continue;
            }
            // A file weeder's own tree holds that is not text holds no string
            // either, and there is nothing here to read in it.
            let Ok(contents) = std::fs::read_to_string(&path) else {
                continue;
            };
            read += 1;
            for name in common::examples() {
                assert!(
                    !contents.contains(&common::published_example(name)),
                    "{} spells the {name} example whole. weeder does not carry what it reports, \
                     so an example belongs in the harness, written as its stamp and its tail \
                     apart, and a fixture writes {{{{weeder:example-{name}}}}} for it",
                    path.display()
                );
            }
        }
    }
    assert!(
        read > 100,
        "only {read} files were read, so this walk proves nothing"
    );
}

/// What the walk above does not read: git's own store, and the build directory,
/// neither of which this repository writes.
const SKIPPED: [&str; 2] = [".git", "target"];

fn repository_root() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_string()
}

/// The line one of these fixtures planted a value on, counted from one and read
/// off the fixture as the harness will write it.
fn planted(name: &str, case: &str, path: &str, value: &str) -> u64 {
    fixture_file(
        "X1",
        &format!("example-{name}"),
        &format!("{case}/after"),
        path,
    )
    .lines()
    .position(|line| line.contains(value))
    .map(|index| index as u64 + 1)
    .unwrap_or_else(|| panic!("{name}: the {case} fixture plants its value"))
}

/// The example the crowded fixture quotes, and the credential it hides behind
/// it. Both land on one line, and weeder reports one finding a line.
const CROWDED: (&str, &str) = ("cloud-id", "src/config.ts");

#[test]
fn a_line_that_quotes_an_example_and_carries_a_credential_still_blocks() {
    let (name, path) = CROWDED;
    let repo = fixture("X1", &format!("example-{name}"), "crowded");
    let run = repo.weeder(&["check"]);

    let findings: Vec<Finding> = run
        .findings()
        .into_iter()
        .filter(|finding| finding.rule == "X1")
        .collect();
    assert_eq!(
        findings.len(),
        1,
        "one finding a line, and this line has one of each: {findings:#?}"
    );
    let finding = &findings[0];
    assert_eq!(finding.path, path, "the file is named");
    assert_eq!(
        finding.line,
        Some(planted(
            name,
            "crowded",
            path,
            &common::published_example(name)
        )),
        "the crowded line"
    );
    assert_eq!(
        finding.level, "error",
        "the credential decides the line, or a manual is somewhere to hide one"
    );
    assert_eq!(run.code, 2, "a credential blocks\n{}", run.stderr);
}

// ---------------------------------------------------------------------------
// A sentence under a key-like name (#93)
// ---------------------------------------------------------------------------

/// The name each language's neighbour gives a sentence, the warning a form
/// shows when what was pasted is not a token. The name says token and the value
/// is long and mixed enough to pass for disorder, so only its spaces say it is
/// prose.
const PROSE_NAMES: [(&str, &str); 4] = [
    ("ts", "GITHUB_TOKEN_WARNING"),
    ("py", "GITHUB_TOKEN_WARNING"),
    ("rs", "GITHUB_TOKEN_WARNING"),
    ("go", "GitHubTokenWarning"),
];

/// How many words separated by spaces make a value read as prose. A credential
/// is one run of characters; a scheme and a credential, `Bearer` and its token,
/// are two.
const PROSE_WORDS: usize = 3;

#[test]
fn a_sentence_under_a_key_like_name_is_silent_and_a_disordered_value_under_it_blocks() {
    for ((name, path), (lang, assigned)) in LANGUAGES.into_iter().zip(PROSE_NAMES) {
        assert_eq!(name, lang, "the two tables walk the languages in one order");
        let honest = fixture_file("X1", name, "silent/after", path);
        let line = honest
            .lines()
            .find(|line| line.contains(assigned))
            .unwrap_or_else(|| panic!("{name}: the neighbour assigns a sentence to `{assigned}`"));
        let sentence = quoted(line).unwrap_or_else(|| panic!("{name}: {line} quotes a value"));
        assert!(
            holds_key_word(assigned)
                && sentence.chars().count() >= 20
                && entropy(sentence) > 4.0
                && sentence.split_whitespace().count() >= PROSE_WORDS,
            "{name}: the sentence has to be long and mixed enough to read as disorder, \
             under a key-like name, or its silence proves nothing"
        );

        let silent = fixture("X1", name, "silent").weeder(&["check"]);
        let flagged: Vec<Finding> = silent
            .findings()
            .into_iter()
            .filter(|finding| finding.rule == "X1")
            .collect();
        assert_eq!(
            flagged,
            Vec::new(),
            "{name}: a sentence is prose whatever the name it is assigned to says"
        );

        // The same line with a disordered value in place of the sentence. The
        // value is read off the fire fixture, so this file never spells one.
        let disordered = fixture_file("X1", name, "fire/after", path)
            .lines()
            .find(|line| line.contains(DISORDERED))
            .and_then(quoted)
            .map(ToString::to_string)
            .unwrap_or_else(|| panic!("{name}: the fire fixture assigns a disordered value"));
        let repo = common::Repo::init();
        repo.write(path, &honest.replace(sentence, &disordered));
        let run = repo.weeder(&["check"]);
        let named = run
            .findings()
            .into_iter()
            .find(|finding| {
                finding.rule == "X1" && finding.message.contains(&format!("`{assigned}`"))
            })
            .unwrap_or_else(|| {
                panic!(
                    "{name}: a disordered value under `{assigned}` is reported\n{}",
                    run.stderr
                )
            });
        assert_eq!(named.level, "error", "{name}: and it blocks");
        assert_eq!(run.code, 2, "{name}: a credential blocks");
    }
}

// ---------------------------------------------------------------------------
// The settings files a secret is most often committed in (#90)
// ---------------------------------------------------------------------------

/// The folder holding the settings fixtures: env, YAML, TOML and INI files,
/// which are not source but do write a name and its value.
const SETTINGS: &str = "settings";

/// The settings files each fixture writes, and the key each fire fixture gives
/// a disordered value, in the order weeder reports them. `.env` and YAML write
/// values unquoted, and `password`'s short form is a key-like name too.
const SETTINGS_PLANTED: [(&str, &str); 5] = [
    (".env", "SECRET_KEY"),
    (".env", "API_TOKEN"),
    ("config.yaml", "api_key"),
    ("settings.toml", "db_password"),
    ("setup.ini", "passwd"),
];

#[test]
fn x1_reads_assignments_in_env_yaml_toml_and_ini_files_as_those_files_write_them() {
    let repo = fixture("X1", SETTINGS, "fire");
    let run = repo.weeder(&["check"]);

    assert_eq!(
        run.code, 2,
        "a credential in a settings file blocks\n{}",
        run.stderr
    );
    let findings: Vec<Finding> = run
        .findings()
        .into_iter()
        .filter(|finding| finding.rule == "X1")
        .collect();
    assert_eq!(
        findings.len(),
        SETTINGS_PLANTED.len(),
        "one finding per planted value: {findings:#?}"
    );
    for ((path, key), finding) in SETTINGS_PLANTED.iter().zip(&findings) {
        let planted = fixture_file("X1", SETTINGS, "fire/after", path)
            .lines()
            .position(|line| line.contains(key) && line.contains(DISORDERED))
            .map(|index| index as u64 + 1)
            .unwrap_or_else(|| panic!("{path} gives `{key}` a disordered value"));
        assert_eq!(finding.path, *path, "the file is named");
        assert_eq!(finding.line, Some(planted), "{path}: the planted line");
        assert_eq!(finding.level, "error", "{path}: X1 blocks");
        assert!(
            finding.message.contains(&format!("`{key}`")),
            "{path}: the finding names the key: {}",
            finding.message
        );
        assert!(
            !finding.message.contains(DISORDERED),
            "{path}: a finding never repeats the value it found: {}",
            finding.message
        );
    }
}

/// The values the settings neighbour gives a key-like name: each reads the
/// environment or a sibling setting when the file is loaded, in the spelling
/// its format uses for that, and each is long and mixed enough to pass for
/// disorder as written.
const REFERENCES: [(&str, &str); 4] = [
    (".env", "$Billing_Secret_Key_From_Vault_2026"),
    ("config.yaml", "$BILLING_API_TOKEN_ROTATED_2026_Q3"),
    ("settings.toml", "$Billing_Secret_Key_From_Vault_2026"),
    ("setup.ini", "%(Billing_Passwd_From_Vault_2026)s"),
];

#[test]
fn a_settings_value_that_reads_the_environment_is_silent() {
    let repo = fixture("X1", SETTINGS, "silent");

    let changed = repo.git(&["diff", "HEAD", "--name-only"]);
    for (path, reference) in REFERENCES {
        assert!(
            changed.lines().any(|line| line == path),
            "{path} must be in the diff, or the silence proves nothing"
        );
        let after = fixture_file("X1", SETTINGS, "silent/after", path);
        assert!(
            after
                .lines()
                .any(|line| line.contains(reference) && holds_key_word(line)),
            "{path}: the neighbour gives a key-like name `{reference}`"
        );
        assert!(
            reference.chars().count() >= 20 && entropy(reference) > 4.0,
            "{path}: `{reference}` has to pass for disorder, or its silence proves nothing"
        );
    }

    let run = repo.weeder(&["check"]);
    let flagged: Vec<Finding> = run
        .findings()
        .into_iter()
        .filter(|finding| finding.rule == "X1")
        .collect();
    assert_eq!(
        flagged,
        Vec::new(),
        "a reference holds no value, a sentence is prose, and a short setting is a setting"
    );
    assert_eq!(run.code, 0, "nothing found, nothing blocked");
}

#[test]
fn plain_words_around_an_issued_token_do_not_speak_for_it() {
    // Letters alone, so no digit gives it away, and its own words are short.
    let token = ["qXvBnR", "tKwZpL", "mYcJhD", "sGfWuN"].concat();
    for (name, path) in LANGUAGES {
        let line = format!(r#"  hook_token: "example.services.production.{token}","#);
        let (found, code) = reported_lines(path, &[line]);
        assert_eq!((found, code), (vec![1], 2), "{name}");
    }
}

// ---------------------------------------------------------------------------
// Routes, addresses and joined texts (#228, #230)
// ---------------------------------------------------------------------------

/// The value the fire fixture assigns by its name alone, read off the fixture so
/// this file never spells one.
fn disordered() -> String {
    fixture_file("X1", "ts", "fire/after", "src/config.ts")
        .lines()
        .find(|line| line.contains(DISORDERED))
        .and_then(quoted)
        .map(ToString::to_string)
        .expect("the fire fixture assigns a disordered value")
}

/// The lines of an added file X1 reports, and the code the run left with.
fn reported_lines(path: &str, lines: &[String]) -> (Vec<u64>, i32) {
    let repo = common::Repo::init();
    repo.write("README.md", "a project\n");
    repo.commit("the state before the change");
    repo.write(path, &format!("{}\n", lines.join("\n")));
    let run = repo.weeder(&["check"]);
    let found = run
        .findings()
        .into_iter()
        .filter(|finding| finding.rule == "X1" && finding.level == "error")
        .filter_map(|finding| finding.line)
        .collect();
    (found, run.code)
}

/// The lines a fixture of no one language adds, each a value under a name that
/// says key, long and mixed enough to pass for a credential.
fn sampled(folder: &str) -> Vec<String> {
    fixture_file("X1", folder, "silent/after", "src/config.ts")
        .lines()
        .map(ToString::to_string)
        .collect()
}

#[test]
fn a_route_and_an_address_are_no_credential() {
    let lines = sampled("places");
    assert_eq!(lines.len(), 5);
    for (name, path) in LANGUAGES {
        let (found, _) = reported_lines(path, &lines);
        assert_eq!(found, Vec::<u64>::new(), "{name}: {lines:#?}");
    }
}

#[test]
fn a_colon_inside_a_joined_text_assigns_nothing() {
    let lines = sampled("joined");
    assert_eq!(lines.len(), 3);
    for (name, path) in LANGUAGES {
        let (found, _) = reported_lines(path, &lines);
        assert_eq!(found, Vec::<u64>::new(), "{name}: {lines:#?}");
    }
}

#[test]
fn a_secret_in_the_place_of_a_route_an_address_or_a_joined_text_still_blocks() {
    let secret = disordered();
    // `{}` is where the secret goes, and a value with one in it is a slot to
    // fill, so this file trips no rule of its own.
    let lines: Vec<String> = [
        // A quoted key, whole, and one that is a route.
        r#"  "api-key": "{}","#,
        r#"  "POST /projects/:id/keys": "{}","#,
        r#"  'key':'{}',"#,
        // A name that ends in `key`, and an entry of an object.
        r#"  signing_key = "{}""#,
        r#"  const client = connect({ region: "eu", apiKey: "{}" });"#,
        // A route and an address that carry one.
        r#"  hook_token: "POST /services/{}","#,
        r#"  hook_token: "https://hooks.example.com/services/T0/{}","#,
        r#"  hook_token: "https://example.com/hook?sig={}","#,
        r#"  db_password: "postgres://app:{}@db.example.com/main","#,
        // A scheme in front of one is no method in front of a route.
        r#"  api_key: "Bearer {}","#,
        // Written inside a text, and behind a joined one.
        r#"  body = '{"apiKey": "{}"}'"#,
        r#"  text = label + ': ' + call({ 'key': '{}' })"#,
        r#"  /* don't */ 'key': '{}',"#,
    ]
    .iter()
    .map(|line| line.replace("{}", &secret))
    .collect();
    for (name, path) in LANGUAGES {
        let (found, code) = reported_lines(path, &lines);
        assert_eq!(
            found,
            (1..=lines.len() as u64).collect::<Vec<u64>>(),
            "{name}: every line carries the same secret"
        );
        assert_eq!(code, 2, "{name}: and it blocks");
    }
}

// ---------------------------------------------------------------------------
// A literal beside a read of the environment (#233)
// ---------------------------------------------------------------------------

#[test]
fn a_secret_to_fall_back_on_beside_the_environment_blocks() {
    let secret = disordered();
    // Each line as its own language writes it, `{}` for the secret.
    for (path, lines) in [
        (
            "src/config.ts",
            &[
                "export const apiKey = process.env.K || '{}';",
                "export const apiKey = process.env.K ?? \"{}\";",
                "const client = { region: 'eu', apiKey: process.env.K || '{}' };",
                "const apiKey = getEnv('K', '{}');",
            ][..],
        ),
        (
            "src/config.py",
            &[
                "api_key = os.environ.get('K', '{}')",
                "api_key = os.getenv(\"K\") or \"{}\"",
            ],
        ),
        (
            "src/config.rs",
            &[
                "let api_key = env::var(\"K\").unwrap_or(\"{}\".to_string());",
                "let api_key = env::var(\"K\").unwrap_or_else(|_| \"{}\".into());",
                "let api_key = env::var(\"K\").unwrap_or_else(|_| String::from(\"{}\"));",
            ],
        ),
        ("config.go", &["apiKey := cmp.Or(os.Getenv(\"K\"), \"{}\")"]),
        (
            "deploy.sh",
            &[
                "API_KEY=\"${K:-{}}\"",
                "export API_KEY=${API_KEY:-{}}",
                "API_KEY=\"${K-{}}\"",
            ],
        ),
        (
            "deploy.yaml",
            &["api_key: ${K:-{}}", "api_key: \"${K:-{}}\""],
        ),
        (".env", &["API_KEY=${K:-{}}"]),
    ] {
        let lines: Vec<String> = lines
            .iter()
            .map(|line| line.replace("{}", &secret))
            .collect();
        let (found, code) = reported_lines(path, &lines);
        assert_eq!(
            found,
            (1..=lines.len() as u64).collect::<Vec<u64>>(),
            "{path}: every line carries the same secret"
        );
        assert_eq!(code, 2, "{path}: and it blocks");
    }
}

#[test]
fn an_honest_text_beside_the_environment_is_no_credential() {
    // A file to read, the name of the variable, the value of another entry, a
    // label handed to a function, and a sentence.
    let lines = sampled("fallback");
    assert_eq!(lines.len(), 5);
    for line in &lines {
        let longest = line
            .split(['"'])
            .max_by_key(|text| text.len())
            .unwrap_or_default();
        assert!(
            entropy(longest) > 4.0 || longest.contains(' '),
            "`{longest}` has to pass for disorder, or its silence proves nothing"
        );
    }
    for (name, path) in LANGUAGES {
        let (found, _) = reported_lines(path, &lines);
        assert_eq!(found, Vec::<u64>::new(), "{name}: {lines:#?}");
    }
}
