//! Library half of the `neume` command-line tool.
//!
//! The binary in `src/main.rs` is a thin shell over the public types
//! and functions defined here. Splitting this way lets the integration
//! tests exercise the same code paths without re-running the binary.

#![doc(html_root_url = "https://docs.rs/neume-cli/0.0.0")]

pub mod export;
pub mod parse;

use clap::{Parser, Subcommand};

/// Top-level CLI for the `neume` binary.
#[derive(Parser, Debug)]
#[command(
    name = "neume",
    about = "Composable composition + live performance environment.",
    version
)]
pub struct Cli {
    /// Subcommand to run.
    #[command(subcommand)]
    pub command: Command,
}

/// The set of subcommands available on the `neume` binary.
#[derive(Subcommand, Debug)]
pub enum Command {
    /// Parse a `.neu` file and report whether the source is well-formed.
    Parse(parse::ParseArgs),
    /// Render a JSON-shaped pattern to a target file format.
    Export(export::ExportArgs),
}

/// Errors surfaced by the CLI library.
#[derive(Debug, thiserror::Error)]
pub enum CliError {
    /// Failure parsing the input pattern JSON.
    #[error("input pattern JSON parse error: {0}")]
    Json(#[from] serde_json::Error),
    /// Failure reading or writing files.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// Failure writing a MIDI file.
    #[error("MIDI write error: {0}")]
    Midi(#[from] neume_output::MidiWriteError),
    /// Failure writing a MusicXML file.
    #[error("MusicXML write error: {0}")]
    MusicXml(#[from] neume_output::MusicXmlError),
    /// The supplied source did not parse as valid neume DSL.
    #[error("source contains parse errors")]
    ParseFailure,
}

/// Dispatch a parsed [`Cli`] to the appropriate subcommand handler.
pub fn run(cli: &Cli) -> Result<(), CliError> {
    match &cli.command {
        Command::Parse(args) => parse::run(args),
        Command::Export(args) => export::run(args),
    }
}
