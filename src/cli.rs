//! What a person or a hook may type: every subcommand, every flag, and the
//! sentence `--help` gives each. A flag's value is turned here into the word the
//! face takes, so nothing past `main` knows the command line exists.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};
use weeder::core::hook::Harness;
use weeder::faces::{rules, Format, Untracked};

#[derive(Debug, Parser)]
#[command(name = "weeder", version, about = "the judge of the diff")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Judge a diff: the index and the working tree against HEAD by default.
    Check(CheckArgs),
    /// Judge the repository as it is: what the docs cite and the tree no longer
    /// has, exports nothing references, stale work markers, lagging pins.
    Scan(ScanArgs),
    /// Put weeder's judgement in git itself, through hooks git cannot be talked
    /// out of running.
    Guard(GuardArgs),
    /// Answer an agent harness's hook event, read as JSON on stdin, in the
    /// shape that harness reads its hooks' answers in.
    Hook(HarnessArgs),
    /// Print the rule catalogue and the level each rule carries.
    Rules(RulesArgs),
    /// Prove a test fails without the change it covers: run the command over
    /// the test commit alone on the base, then over the implementation.
    ///
    /// weeder does not offer this face, and `docs/bite-2026-09.md` holds the
    /// measurement that decided it. A phased node lands one commit, its tests
    /// and its implementation together, so the test commit bite has to apply on
    /// its own is one no conductor here produces. The code and its proofs stay
    /// in the tree so the measurement can be run again; the day a conductor
    /// commits its phases apart, this line loses its `hide` and weeder offers the
    /// face.
    #[command(hide = true)]
    Bite(BiteArgs),
}

#[derive(Debug, Args)]
pub struct BiteArgs {
    /// The command that runs the tests.
    #[arg(long, value_name = "command")]
    pub test: String,
    /// Apply the test commit to this ref, rather than to the commit two below
    /// the implementation.
    #[arg(long, value_name = "ref")]
    pub base: Option<String>,
    /// The commit carrying the tests, rather than the one below the implementation.
    #[arg(long, value_name = "ref")]
    pub test_commit: Option<String>,
    /// The commit carrying the change the tests cover, rather than HEAD.
    #[arg(long, value_name = "ref")]
    pub impl_commit: Option<String>,
    /// How long the test command may take, in seconds.
    #[arg(long, value_name = "secs")]
    pub timeout: Option<u64>,
    /// Write SARIF or a table, rather than choosing by what stdout is.
    #[arg(long, value_enum, value_name = "format")]
    pub format: Option<ReportFormat>,
    /// Read weeder.toml from here instead of the repository root.
    #[arg(long, value_name = "path")]
    pub config: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct HarnessArgs {
    /// The harness whose event is on stdin.
    #[arg(value_enum, value_name = "harness")]
    pub harness: HookHarness,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum HookHarness {
    Claude,
    Gemini,
    Codex,
}

#[derive(Debug, Args)]
pub struct GuardArgs {
    #[command(subcommand)]
    pub command: GuardCommand,
}

#[derive(Debug, Subcommand)]
pub enum GuardCommand {
    /// Write the hooks and point core.hooksPath at them.
    Install(InstallArgs),
    /// Say whether every hook is still live, and name what is not.
    Status,
    /// Take the hooks away and put back the hooks path that was there.
    Uninstall,
    /// The pre-commit hook: judge the index. git runs this.
    PreCommit,
    /// The commit-msg hook: judge the index again with the message's
    /// Weeder-allow trailers honoured, which is the stage that reads them. git
    /// runs this, and hands it the file the message is being written in.
    CommitMsg(CommitMsgArgs),
    /// The pre-push hook: judge what is being pushed, and keep protected
    /// branches from being rewritten. git runs this, and writes the refs on stdin.
    PrePush(HookArgs),
    /// The pre-rebase hook: refuse rewriting a protected branch. git runs this.
    PreRebase(HookArgs),
}

#[derive(Debug, Args)]
pub struct InstallArgs {
    /// Write the hooks here instead of weeder-hooks in the git directory every
    /// worktree shares. A relative path is resolved in each worktree's own root.
    #[arg(long, value_name = "dir")]
    pub hooks_dir: Option<PathBuf>,
    /// A branch the hooks refuse to rewrite. Repeat it for more; leaving it out
    /// leaves the hooks reading weeder.toml every time git runs them.
    #[arg(long, value_name = "branch")]
    pub protect: Vec<String>,
    /// Point git at weeder's hooks even where it runs another directory's hooks
    /// today. Those stop running until weeder guard uninstall puts the setting
    /// back.
    #[arg(long)]
    pub replace: bool,
}

#[derive(Debug, Args)]
pub struct CommitMsgArgs {
    /// The file git is having the commit message written in.
    #[arg(value_name = "message-file")]
    pub message_file: PathBuf,
}

#[derive(Debug, Args)]
pub struct HookArgs {
    /// A branch the hook refuses to rewrite, as the installed bundle names them.
    #[arg(long, value_name = "branch")]
    pub protect: Vec<String>,
    /// What git puts after the hook's name.
    #[arg(value_name = "argument")]
    pub arguments: Vec<String>,
}

#[derive(Debug, Args)]
pub struct CheckArgs {
    /// Judge the tree against the last commit this ref and HEAD share, their
    /// merge-base, as a pull request shows the change.
    #[arg(long, value_name = "ref")]
    pub base: Option<String>,
    /// Judge the index alone, the view a pre-commit hook has.
    #[arg(long)]
    pub staged: bool,
    /// The paths the change may touch; every file is still judged.
    #[arg(long, value_name = "glob")]
    pub scope: Vec<String>,
    /// Judge the files git has never been told about, or leave them out.
    /// Included by default when the working tree is judged against HEAD, and
    /// left out with --staged and --base.
    #[arg(long, value_enum, value_name = "untracked")]
    pub untracked: Option<UntrackedFiles>,
    /// Report suppressed findings at their own level, and refuse to guess.
    #[arg(long)]
    pub strict: bool,
    /// Write SARIF, a table, or the markdown of a pull-request comment, rather
    /// than choosing between SARIF and a table by what stdout is.
    #[arg(long, value_enum, value_name = "format")]
    pub format: Option<CheckFormat>,
    /// Link each finding in the markdown to its line under this address: the
    /// judged commit's files, such as https://github.com/owner/repo/blob/<sha>.
    #[arg(long, value_name = "url")]
    pub link_base: Option<String>,
    /// Read weeder.toml from here instead of from the base the change is
    /// judged against.
    #[arg(long, value_name = "path")]
    pub config: Option<PathBuf>,
    /// The message of the commit being prepared, for its Weeder-allow trailers.
    #[arg(long, value_name = "path")]
    pub message_file: Option<PathBuf>,
    /// The pull request's reviews as the forge answered: its head, every
    /// review, and each reviewer's permission, in one JSON file. Under --strict
    /// a Weeder-allow trailer on the --base range is honoured once a person
    /// with write access approved the judged commit.
    #[arg(long, value_name = "path")]
    pub reviews: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct ScanArgs {
    /// The rules to run, by id. Repeat the flag or separate ids with a comma;
    /// leaving it out runs every scan rule weeder.toml leaves on.
    #[arg(long, value_name = "ids")]
    pub rules: Vec<String>,
    /// Write SARIF or a table, rather than choosing by what stdout is.
    #[arg(long, value_enum, value_name = "format")]
    pub format: Option<ReportFormat>,
    /// Read weeder.toml from here instead of the repository root.
    #[arg(long, value_name = "path")]
    pub config: Option<PathBuf>,
    /// Ask the registries for the latest release of everything the manifests
    /// pin, write .plotplot/weeder/registry-snapshot.json, and scan against it.
    #[arg(long)]
    pub refresh_snapshot: bool,
}

#[derive(Debug, Args)]
pub struct RulesArgs {
    /// Print the catalogue as a table or as json.
    #[arg(long, value_enum, value_name = "format", default_value_t = RulesFormat::Table)]
    pub format: RulesFormat,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum UntrackedFiles {
    Include,
    Exclude,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CheckFormat {
    Sarif,
    Table,
    Markdown,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum ReportFormat {
    Sarif,
    Table,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum RulesFormat {
    Table,
    Json,
}

impl From<HookHarness> for Harness {
    fn from(harness: HookHarness) -> Harness {
        match harness {
            HookHarness::Claude => Harness::Claude,
            HookHarness::Gemini => Harness::Gemini,
            HookHarness::Codex => Harness::Codex,
        }
    }
}

impl From<UntrackedFiles> for Untracked {
    fn from(untracked: UntrackedFiles) -> Untracked {
        match untracked {
            UntrackedFiles::Include => Untracked::Include,
            UntrackedFiles::Exclude => Untracked::Exclude,
        }
    }
}

impl From<ReportFormat> for Format {
    fn from(format: ReportFormat) -> Format {
        match format {
            ReportFormat::Sarif => Format::Sarif,
            ReportFormat::Table => Format::Table,
        }
    }
}

impl From<RulesFormat> for rules::Format {
    fn from(format: RulesFormat) -> rules::Format {
        match format {
            RulesFormat::Table => rules::Format::Table,
            RulesFormat::Json => rules::Format::Json,
        }
    }
}
