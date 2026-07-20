//! Entry point for the `neume` command-line tool.
//!
//! All logic lives in `neume_cli::run`; this file exists only to wire
//! `clap`'s parser to the library and translate any [`CliError`] into
//! a non-zero exit code.

use clap::Parser;
use neume_cli::{Cli, CliError, run};

fn main() {
    let cli = Cli::parse();
    if let Err(err) = run(&cli) {
        eprintln!("error: {err}");
        std::process::exit(exit_code_for(&err));
    }
}

/// Map a [`CliError`] to a process exit status. This function is the
/// source of truth for the exit-code table in `book/src/reference/cli.md`;
/// update that table whenever a variant's code changes here. Success is
/// `0`; `1` is never produced.
fn exit_code_for(err: &CliError) -> i32 {
    match err {
        CliError::Io(_) => 2,
        CliError::Json(_) => 3,
        CliError::Midi(_) | CliError::MusicXml(_) => 4,
        CliError::ParseFailure => 5,
        CliError::UnknownGenre { .. }
        | CliError::UnknownRecipe { .. }
        | CliError::UnknownVoice { .. } => 6,
        CliError::ComposeRequiresNames | CliError::Compose(_) => 7,
        CliError::Schedule(_) | CliError::NoVoices | CliError::AmbiguousVoice { .. } => 8,
        CliError::FromProgram(_) => 9,
        CliError::Output(_) => 10,
        CliError::ImportResolution(_) => 11,
    }
}
