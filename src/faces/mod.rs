//! The subcommands. A face gathers what it needs through the seams, asks core
//! for a judgement, and hands the caller an `Answer` to write out.

pub mod bite;
pub mod check;
pub mod guard;
pub mod hook;
pub(crate) mod law;
pub(crate) mod read;
pub mod rules;
pub mod scan;

/// How a face writes what it found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Sarif,
    Table,
}

/// SARIF when stdout is not a terminal, a table when it is, and `--format`
/// overrides both. A machine reading a pipe gets the log; a person gets the table.
pub fn format_for(requested: Option<Format>, stdout_is_terminal: bool) -> Format {
    match requested {
        Some(format) => format,
        None if stdout_is_terminal => Format::Table,
        None => Format::Sarif,
    }
}

/// What a face decided, and what it could not do. Writing to a stream and
/// leaving with a code is the caller's job, so a face stays testable whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub code: i32,
    pub stdout: String,
    /// One line per thing weeder could not do, in the order it met them.
    pub stderr: Vec<String>,
}

/// Whether a run judges the files git has never been told about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Untracked {
    Include,
    Exclude,
}
