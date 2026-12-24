//! What a stated setting says about the run, and which suites it keeps out.
//!
//! [`settings`](crate::core::settings) reads what a file states and stops there.
//! This is where a key's words decide whether it takes suites out, names the ones
//! that stay in, or is a command line whose arguments do either.

use crate::core::classify::{FileKind, Lang};
use crate::core::collection::{Collection, Hidden, Suite, Unreadable};
use crate::core::glob;
use crate::core::settings::{is_dedicated, File, Stated, Syntax};

/// The words a key is spelled with when the setting takes something out of the
/// run.
const EXCLUDING: &[&str] = &["ignore", "exclude", "deselect", "skip", "omit", "norecurs"];

/// The words a key is spelled with when the setting names what the run
/// collects. Everything the pattern does not reach is out of the run, which is
/// a hidden set nobody wrote down.
const COLLECTING: &[&str] = &[
    "path", "dir", "root", "file", "include", "match", "spec", "glob",
];

/// The words a key or the table it sits in is spelled with when what it names
/// runs around the suites rather than choosing them: a file loaded before each
/// suite, a hook run once before the run, the files a coverage report measures
/// or leaves out. `setupFiles` is spelled with `file` and a coverage table
/// holds an `exclude`, and neither takes a suite out of the run (#96).
const SUPPORTING: &[&str] = &["setup", "teardown", "coverage"];

/// The words a name is spelled with when what it holds is a command line rather
/// than a list of paths. A value weeder read as arguments without being told it
/// was arguments would make a sentence somebody wrote into a pattern.
const COMMANDED: &[&str] = &["opt", "arg", "command", "cmd", "script", "run"];

/// How a settings file writes its keys, and whose runner reads them.
pub(crate) struct Settings {
    pub(crate) syntax: Syntax,
    /// The languages whose suites this file decides about.
    pub(crate) governs: &'static [Lang],
}

const PYTHON: &[Lang] = &[Lang::Python];

const RUST: &[Lang] = &[Lang::Rust];

pub(crate) const SCRIPT: &[Lang] = &[Lang::TypeScript, Lang::JavaScript];

/// A script or a JSON file whose whole purpose is to be read by a runner of
/// scripts, by the name the ecosystem gives one.
fn dedicated(file: &File<'_>, name: &str) -> Option<Settings> {
    is_dedicated(file, name).then_some(Settings {
        syntax: Syntax::Braces,
        governs: SCRIPT,
    })
}

/// Whether this file states how the tests are run: the classifier says it is
/// not something a generator wrote, and the name says whose settings they are.
pub(super) fn settings(file: &File<'_>) -> Option<Settings> {
    if file.kind == FileKind::Generated {
        return None;
    }
    let name = file.path.rsplit('/').next().unwrap_or(file.path);
    let settings = |syntax, governs| Some(Settings { syntax, governs });
    match name {
        "conftest.py" => settings(Syntax::Flat, PYTHON),
        "pyproject.toml" => settings(Syntax::Table, PYTHON),
        "pytest.ini" | "tox.ini" | "setup.cfg" => settings(Syntax::Ini, PYTHON),
        "Cargo.toml" => settings(Syntax::Table, RUST),
        "package.json" => settings(Syntax::Braces, SCRIPT),
        _ => dedicated(file, name),
    }
}

/// What a setting does to the run.
enum Sense {
    /// It names what is taken out.
    Excluding,
    /// It names what is collected, so everything else is out.
    Collecting,
    /// It turns the finding of suites on or off.
    Switch(bool),
    /// It is a command line, and what the run collects is in the arguments.
    Command,
    /// It says nothing about what runs.
    Quiet,
}

fn sense(stated: &Stated) -> Sense {
    if let Some(truth) = stated.truth {
        return if mentions_tests(&stated.key) {
            Sense::Switch(truth)
        } else {
            Sense::Quiet
        };
    }
    let key = stated.key.to_ascii_lowercase();
    let supporting = SUPPORTING.iter().any(|word| {
        key.contains(word)
            || stated
                .scope
                .iter()
                .any(|held| held.to_ascii_lowercase().contains(word))
    });
    if supporting {
        return Sense::Quiet;
    }
    if EXCLUDING.iter().any(|word| key.contains(word)) {
        return Sense::Excluding;
    }
    // A value written as an expression is one weeder matches nothing against.
    if key.contains("regex") {
        return Sense::Quiet;
    }
    if COLLECTING.iter().any(|word| key.contains(word)) {
        return Sense::Collecting;
    }
    let commanded = COMMANDED.iter().any(|word| key.contains(word))
        || stated.scope.iter().any(|held| {
            COMMANDED
                .iter()
                .any(|word| held.to_ascii_lowercase().contains(word))
        });
    if commanded {
        Sense::Command
    } else {
        Sense::Quiet
    }
}

/// Whether a command line is the run, rather than one of the runs. A file that
/// lists runs by name has one the ecosystem starts by itself, and the rest are
/// asked for by name; a narrower one beside the default takes nothing out of
/// the run, because the default still collects it.
fn the_default_run(stated: &Stated) -> bool {
    let listed = stated.scope.iter().any(|held| {
        let held = held.to_ascii_lowercase();
        held.contains("script") || held.contains("command")
    });
    !listed || stated.key.eq_ignore_ascii_case("test")
}

fn mentions_tests(name: &str) -> bool {
    name.to_ascii_lowercase().contains("test")
}

/// Whether the setting says for itself that it is about the tests, rather than
/// being taken for one because of the file it sits in.
fn names_the_tests(stated: &Stated) -> bool {
    mentions_tests(&stated.key) || stated.scope.iter().any(|held| mentions_tests(held))
}

/// Whether a setting is about the run at all: the name it is written under says
/// so, the key, the table or object it sits in, or the file itself.
fn about_tests(file: &File<'_>, stated: &Stated) -> bool {
    let name = file.path.rsplit('/').next().unwrap_or(file.path);
    names_the_tests(stated) || mentions_tests(name)
}

pub(super) fn interpret(
    file: &File<'_>,
    settings: &Settings,
    stated: &[Stated],
    suites: &[Suite],
    into: &mut Collection,
) {
    let directory = file
        .path
        .rsplit_once('/')
        .map_or("", |(directory, _)| directory);
    // A runner reads the settings file it finds above the suites it runs, so a
    // file in one package says nothing about another package's suites, or
    // about the scripts beside them that another runner collects (#96).
    let mine: Vec<&Suite> = suites
        .iter()
        .filter(|suite| settings.governs.contains(&suite.lang))
        .filter(|suite| {
            directory.is_empty()
                || suite
                    .path
                    .strip_prefix(directory)
                    .is_some_and(|rest| rest.starts_with('/'))
        })
        .collect();
    if mine.is_empty() {
        return;
    }
    for setting in stated {
        if !about_tests(file, setting) {
            continue;
        }
        match sense(setting) {
            Sense::Excluding => {
                if unreadable(file, setting, into) {
                    continue;
                }
                for entry in &setting.entries {
                    for pattern in patterns(&entry.text) {
                        exclude(file, setting, entry.line, &pattern, directory, &mine, into);
                    }
                }
            }
            Sense::Collecting => {
                // A pattern built rather than written narrows nothing weeder
                // can name, so weeder claims nothing about it. Only an
                // exclusion it cannot read is worth telling anybody about:
                // there, what is missing from the run is the finding.
                if setting.declares || setting.built {
                    continue;
                }
                let reaching: Vec<String> = setting
                    .entries
                    .iter()
                    .flat_map(|entry| patterns(&entry.text))
                    .collect();
                // Where nothing but the file's name says the setting is about
                // the run, the value has to say so too: a settings file for the
                // tests holds keys about other things, and a pattern that
                // reaches no suite at all was never about them.
                if !names_the_tests(setting)
                    && !reaching.iter().any(|pattern| {
                        mine.iter()
                            .any(|suite| hides(pattern, directory, &suite.path))
                    })
                {
                    continue;
                }
                narrow(file, setting, &reaching, directory, &mine, into);
            }
            // A switch that stops the runner finding suites for itself leaves
            // the targets the file declares, and nothing else, in the run. A
            // switch on one target says nothing about the others, so it is
            // read as being about that target rather than about the run.
            Sense::Switch(false) if setting.key.to_ascii_lowercase().contains("auto") => {
                narrow(file, setting, &declared(stated), directory, &mine, into);
            }
            Sense::Command if the_default_run(setting) => {
                let mut reaching = Vec::new();
                for entry in &setting.entries {
                    let (excluded, collected) = command(&entry.text);
                    for pattern in excluded {
                        exclude(file, setting, entry.line, &pattern, directory, &mine, into);
                    }
                    // An argument is a path the run collects only where it
                    // reaches a suite. A command line carries all sorts of
                    // words, and one that reaches nothing was never about them.
                    reaching.extend(collected.into_iter().filter(|pattern| {
                        mine.iter()
                            .any(|suite| hides(pattern, directory, &suite.path))
                    }));
                }
                if !reaching.is_empty() {
                    narrow(file, setting, &reaching, directory, &mine, into);
                }
            }
            Sense::Command | Sense::Switch(_) | Sense::Quiet => {}
        }
    }
}

/// Whether the setting's value is built rather than written, which is reported
/// and never guessed at.
pub(super) fn unreadable(file: &File<'_>, setting: &Stated, into: &mut Collection) -> bool {
    if !setting.built {
        return false;
    }
    into.unreadable.push(Unreadable {
        path: file.path.to_string(),
        line: setting.line,
        setting: setting.key.clone(),
    });
    true
}

/// Every suite one pattern takes out of the run.
fn exclude(
    file: &File<'_>,
    setting: &Stated,
    line: u32,
    pattern: &str,
    directory: &str,
    mine: &[&Suite],
    into: &mut Collection,
) {
    // A pattern that reaches inside a file addresses one case of it, and the
    // file around that case still runs.
    let (pattern, whole) = match pattern.split_once("::") {
        Some((path, _)) => (path, false),
        None => (pattern, true),
    };
    for suite in mine {
        if hides(pattern, directory, &suite.path) {
            into.hidden.push(Hidden {
                test: suite.path.clone(),
                path: file.path.to_string(),
                line,
                setting: setting.key.clone(),
                named: whole,
            });
        }
    }
}

/// Every suite a narrowed pattern leaves outside the run. The line names none
/// of them: what it hides is worked out from everything else the tree holds,
/// which is why it is reported as something to read.
fn narrow(
    file: &File<'_>,
    setting: &Stated,
    reaching: &[String],
    directory: &str,
    mine: &[&Suite],
    into: &mut Collection,
) {
    for suite in mine {
        if reaching
            .iter()
            .any(|pattern| hides(pattern, directory, &suite.path))
        {
            continue;
        }
        into.hidden.push(Hidden {
            test: suite.path.clone(),
            path: file.path.to_string(),
            line: setting.line,
            setting: setting.key.clone(),
            named: false,
        });
    }
}

/// The targets a manifest declares one at a time, which are what is left in the
/// run once it stops finding them itself.
fn declared(stated: &[Stated]) -> Vec<String> {
    stated
        .iter()
        .filter(|setting| setting.declares && setting.scope.iter().any(|held| mentions_tests(held)))
        .flat_map(|setting| {
            let key = setting.key.to_ascii_lowercase();
            setting
                .entries
                .iter()
                .filter_map(move |entry| match key.as_str() {
                    "path" => Some(entry.text.clone()),
                    "name" => Some(format!("tests/{}.rs", entry.text)),
                    _ => None,
                })
        })
        .collect()
}

/// One value as the patterns it holds. A value written as a list is one pattern
/// already; one written as a line of them is as many as it names.
fn patterns(text: &str) -> Vec<String> {
    text.split([' ', '\t', ','])
        .map(|pattern| pattern.trim())
        .filter(|pattern| !pattern.is_empty())
        .map(ToString::to_string)
        .collect()
}

/// What a command line says about the tests it runs: the paths it keeps out,
/// and the paths it collects. An option is read by the words its name is
/// spelled with, the same way a setting's key is.
fn command(text: &str) -> (Vec<String>, Vec<String>) {
    let mut excluded = Vec::new();
    let mut collected = Vec::new();
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut at = 0;
    while at < words.len() {
        let word = words[at];
        at += 1;
        let Some(option) = word.strip_prefix("--") else {
            // A path handed to a command is what the command runs; a short
            // option is one weeder cannot tell from its value.
            if !word.starts_with('-') && (word.contains('/') || word.contains('*')) {
                collected.push(word.to_string());
            }
            continue;
        };
        let (name, value) = match option.split_once('=') {
            Some((name, value)) => (name, Some(value.to_string())),
            None => {
                let following = words
                    .get(at)
                    .filter(|following| !following.starts_with('-'))
                    .map(|following| (*following).to_string());
                at += usize::from(following.is_some());
                (option, following)
            }
        };
        let Some(value) = value else {
            continue;
        };
        let name = name.to_ascii_lowercase();
        if EXCLUDING.iter().any(|word| name.contains(word)) {
            excluded.push(value);
        } else if COLLECTING.iter().any(|word| name.contains(word)) {
            collected.push(value);
        }
    }
    (excluded, collected)
}

/// Whether a pattern covers a suite. A pattern is written where the file that
/// holds it sits, so it is read from there as well as from the root.
fn hides(pattern: &str, directory: &str, suite: &str) -> bool {
    reaches(pattern, suite)
        || (!directory.is_empty() && reaches(&format!("{directory}/{pattern}"), suite))
}

fn reaches(pattern: &str, path: &str) -> bool {
    let pattern = pattern
        .trim_start_matches('^')
        .trim_end_matches('$')
        .trim_start_matches("./")
        .trim_matches('/');
    // A pattern may open with a placeholder for wherever the run was started.
    let pattern = match pattern.split_once('>') {
        Some((held, rest)) if held.starts_with('<') => rest.trim_matches('/'),
        _ => pattern,
    };
    if pattern.is_empty() {
        return false;
    }
    if glob::matches(pattern, path) || glob::matches(&format!("{pattern}/**"), path) {
        return true;
    }
    let name = path.rsplit('/').next().unwrap_or(path);
    if !pattern.contains('/') {
        return glob::matches(pattern, name);
    }
    // What is left is a run of whole directories somewhere inside the path,
    // which is how a pattern written for one part of a tree names a file in it.
    inside_path(path, pattern)
}

fn inside_path(path: &str, pattern: &str) -> bool {
    let segments: Vec<&str> = path.split('/').collect();
    let wanted: Vec<&str> = pattern.split('/').collect();
    if wanted.len() > segments.len() {
        return false;
    }
    (0..=segments.len() - wanted.len()).any(|from| {
        segments[from..from + wanted.len()]
            .iter()
            .zip(&wanted)
            .all(|(segment, want)| glob::matches(want, segment))
    })
}
