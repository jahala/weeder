//! The way in and the way out. The command line is parsed, the face it names is
//! asked for an `Answer`, the answer is written, and weeder leaves with the code
//! the contract names: 0 clean or warnings only, 2 at least one block-level
//! result, 3 weeder could not run.

mod cli;

use std::io::{IsTerminal, Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use weeder::core::sarif::EXIT_COULD_NOT_RUN;
use weeder::faces::{bite, check, format_for, guard, hook, rules, scan, Answer, Format};

use cli::{
    BiteArgs, CheckArgs, CheckFormat, Cli, Command, GuardArgs, GuardCommand, HarnessArgs,
    ReportFormat, ScanArgs,
};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() -> ExitCode {
    install_panic_hook();
    #[cfg(debug_assertions)]
    fault_if_asked();

    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(error) => return usage(&error),
    };

    let answer = match cli.command {
        Command::Check(args) => run_check(args),
        Command::Scan(args) => run_scan(args),
        Command::Guard(args) => run_guard(args),
        Command::Hook(args) => run_hook(&args),
        Command::Bite(args) => run_bite(args),
        Command::Rules(args) => called_from().map(|cwd| rules::run(args.format.into(), &cwd)),
    };

    write(&answer.unwrap_or_else(could_not_run))
}

fn run_check(args: CheckArgs) -> Result<Answer, String> {
    let format = match (args.format, args.link_base) {
        (Some(CheckFormat::Markdown), links) => check::Output::Markdown { links },
        (_, Some(_)) => return Err(
            "--link-base names where the comment's links point, and only --format markdown writes a comment. pass both, or drop --link-base."
                .to_string(),
        ),
        (Some(CheckFormat::Sarif), None) => check::Output::Sarif,
        (Some(CheckFormat::Table), None) => check::Output::Table,
        (None, None) => written_as(None).into(),
    };

    Ok(check::run(&check::Request {
        cwd: called_from()?,
        base: args.base,
        tip: None,
        brought: Vec::new(),
        staged: args.staged,
        scope: args.scope,
        untracked: args.untracked.map(Into::into),
        strict: args.strict,
        // A trailer is honoured under --strict where the message travels with
        // the change and a person wrote it there. That is a git hook's ground,
        // and `weeder guard` is the caller that stands on it; from the command
        // line --strict reports every allowance at its own level.
        honour_trailers: false,
        reviews: args.reviews,
        format,
        config: args.config,
        message_file: args.message_file,
        version: VERSION.to_string(),
    }))
}

fn run_scan(args: ScanArgs) -> Result<Answer, String> {
    Ok(scan::run(&scan::Request {
        cwd: called_from()?,
        rules: args.rules,
        format: written_as(args.format),
        config: args.config,
        refresh_snapshot: args.refresh_snapshot,
        version: VERSION.to_string(),
    }))
}

fn run_bite(args: BiteArgs) -> Result<Answer, String> {
    Ok(bite::run(&bite::Request {
        cwd: called_from()?,
        test: args.test,
        base: args.base,
        test_commit: args.test_commit,
        impl_commit: args.impl_commit,
        timeout: args.timeout,
        format: written_as(args.format),
        config: args.config,
        version: VERSION.to_string(),
    }))
}

fn run_guard(args: GuardArgs) -> Result<Answer, String> {
    let cwd = called_from()?;
    let command = match args.command {
        GuardCommand::Install(args) => guard::Command::Install(guard::Install {
            hooks_dir: args.hooks_dir,
            protect: args.protect,
            // The path weeder is running from is what the hooks will name, and
            // it is resolved here rather than inside the face: asking the
            // operating system where this process came from is I/O like any other.
            binary: std::env::current_exe().map_err(|error| {
                format!(
                    "weeder could not find out where it is running from: {error}. a hook has to name the binary by its path, so install it from a weeder on disk."
                )
            })?,
            replace: args.replace,
        }),
        GuardCommand::Status => guard::Command::Status,
        GuardCommand::Uninstall => guard::Command::Uninstall,
        GuardCommand::PreCommit => guard::Command::PreCommit,
        GuardCommand::CommitMsg(args) => guard::Command::CommitMsg(guard::CommitMsg {
            message_file: args.message_file,
        }),
        GuardCommand::PrePush(args) => guard::Command::PrePush(guard::PrePush {
            protect: args.protect,
            arguments: args.arguments,
            refs: heard().map_err(|error| {
                format!(
                    "weeder could not read the refs git writes on a pre-push hook's stdin: {error}. the push is refused rather than judged on nothing."
                )
            })?,
        }),
        GuardCommand::PreRebase(args) => guard::Command::PreRebase(guard::PreRebase {
            protect: args.protect,
            arguments: args.arguments,
        }),
    };

    Ok(guard::run(&guard::Request {
        cwd,
        version: VERSION.to_string(),
        command,
    }))
}

fn run_hook(args: &HarnessArgs) -> Result<Answer, String> {
    Ok(hook::run(&hook::Request {
        cwd: called_from()?,
        harness: args.harness.into(),
        event: heard().map_err(|error| {
            format!(
                "weeder could not read the event its harness wrote on stdin: {error}. a hook is asked on stdin, and weeder will not answer a question it did not hear."
            )
        })?,
        version: VERSION.to_string(),
    }))
}

/// The directory weeder was called from.
fn called_from() -> Result<PathBuf, String> {
    std::env::current_dir().map_err(|error| {
        format!(
            "weeder could not read the directory it was called from: {error}. run it from a directory that exists."
        )
    })
}

/// Everything written on stdin.
fn heard() -> std::io::Result<String> {
    let mut text = String::new();
    std::io::stdin().read_to_string(&mut text)?;
    Ok(text)
}

/// The format asked for, or the one stdout reads best.
fn written_as(asked: Option<ReportFormat>) -> Format {
    format_for(asked.map(Into::into), std::io::stdout().is_terminal())
}

/// A panic is a bug in weeder, never a verdict, and a gate that dies part way
/// through judging still has to fail closed: exit 3, one line, and the line says
/// whose fault it is. The hook leaves through `exit` rather than by letting the
/// panic unwind, so a release build, which aborts on a panic and would
/// otherwise leave with a signal, leaves with the same code a debug build does.
fn install_panic_hook() {
    std::panic::set_hook(Box::new(|panic| {
        let mut stderr = std::io::stderr().lock();
        let _ = writeln!(
            stderr,
            "weeder hit a bug and stopped rather than judge: {}. report it with the diff.",
            fault(panic)
        );
        let _ = stderr.flush();
        std::process::exit(EXIT_COULD_NOT_RUN);
    }));
}

/// What the panic said and where it said it, on one line. A payload written
/// across several lines is folded back onto one: whoever reads a hook's output
/// reads a line at a time, and a reason split over three of them is three
/// reasons as far as they can tell.
fn fault(panic: &std::panic::PanicHookInfo<'_>) -> String {
    let said = panic
        .payload_as_str()
        .unwrap_or("a panic that said nothing")
        .split_whitespace()
        .collect::<Vec<&str>>()
        .join(" ");
    match panic.location() {
        // The file is spelled with the platform's separator at compile time;
        // the line reads the same on every platform, so it is written with `/`.
        Some(location) => format!(
            "{said} at {}:{}",
            location.file().replace('\\', "/"),
            location.line()
        ),
        None => said,
    }
}

/// The door a debug build leaves open so the panic hook can be proven on the
/// real binary rather than argued about: weeder panics where it is told to, with
/// the words it is given. `cfg(debug_assertions)` keeps it out of a release
/// build, so the weeder anyone installs has no way to be made to fall over from
/// outside it.
#[cfg(debug_assertions)]
fn fault_if_asked() {
    const ASKED: &str = "WEEDER_PANIC_FOR_TESTS";
    if let Some(reason) = std::env::var_os(ASKED) {
        panic!("{}", reason.to_string_lossy());
    }
}

/// A run that never happened: exit 3, and one line saying what stopped it.
fn could_not_run(reason: String) -> Answer {
    Answer {
        code: EXIT_COULD_NOT_RUN,
        stdout: String::new(),
        stderr: vec![reason],
    }
}

/// `--help` and `--version` are answers, not failures. Anything else weeder could
/// not parse is a run that never happened, so it fails closed with exit 3.
fn usage(error: &clap::Error) -> ExitCode {
    let _ = error.print();
    if error.use_stderr() {
        ExitCode::from(EXIT_COULD_NOT_RUN as u8)
    } else {
        ExitCode::SUCCESS
    }
}

fn write(answer: &Answer) -> ExitCode {
    let mut stdout = std::io::stdout().lock();
    if !answer.stdout.is_empty() && stdout.write_all(answer.stdout.as_bytes()).is_err() {
        // Whoever asked stopped reading. The exit code still carries the verdict.
        return ExitCode::from(answer.code as u8);
    }
    let _ = stdout.flush();

    let mut stderr = std::io::stderr().lock();
    for line in &answer.stderr {
        let _ = writeln!(stderr, "{line}");
    }

    ExitCode::from(answer.code as u8)
}
