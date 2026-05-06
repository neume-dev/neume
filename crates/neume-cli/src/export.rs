//! `neume export` subcommand.
//!
//! Loads a JSON-shaped [`neume_core::Pattern`] from a file (or stdin)
//! and writes it as a MIDI, LilyPond, MusicXML, or Reaper project
//! file.

use std::io::Read;
use std::path::PathBuf;

use clap::{Args, ValueEnum};
use neume_core::Pattern;

use crate::CliError;

/// Output format for `neume export`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum Format {
    /// Standard MIDI File (Type 0).
    Midi,
    /// LilyPond `.ly` source.
    Lilypond,
    /// MusicXML 4.0 partwise document.
    Musicxml,
    /// Reaper project file.
    Rpp,
}

/// `neume export` arguments.
#[derive(Args, Debug)]
pub struct ExportArgs {
    /// Input file containing a JSON-shaped Pattern. Use `-` for stdin.
    #[arg(short = 'i', long = "input")]
    pub input: String,
    /// Destination file path.
    #[arg(short = 'o', long = "output")]
    pub output: PathBuf,
    /// Output format.
    #[arg(short = 'f', long = "format", value_enum)]
    pub format: Format,
    /// Tempo in BPM. Default 120.0.
    #[arg(long = "bpm", default_value_t = 120.0)]
    pub bpm: f64,
    /// Pulses per quarter. Default 480.
    #[arg(long = "ppq", default_value_t = 480u32)]
    pub ppq: u32,
    /// Track or staff name (overrides `pattern.name`). Default empty.
    #[arg(long = "track-name", default_value = "")]
    pub track_name: String,
}

fn read_input(input: &str) -> Result<String, CliError> {
    if input == "-" {
        let mut buf = String::new();
        std::io::stdin().read_to_string(&mut buf)?;
        Ok(buf)
    } else {
        Ok(std::fs::read_to_string(input)?)
    }
}

/// Run the export subcommand.
pub fn run(args: &ExportArgs) -> Result<(), CliError> {
    let json = read_input(&args.input)?;
    let pattern: Pattern = serde_json::from_str(&json)?;

    match args.format {
        Format::Midi => {
            neume_output::write_midi(
                &pattern,
                &args.output,
                args.bpm,
                args.ppq,
                &args.track_name,
                &[],
            )?;
        }
        Format::Lilypond => {
            let staff = if args.track_name.is_empty() {
                "neume"
            } else {
                args.track_name.as_str()
            };
            let opts = neume_output::LilyPondOptions {
                staff_name: staff,
                bpm: args.bpm,
                ppq: args.ppq,
                bar_ticks: neume_core::ticks::BAR,
                title: "",
            };
            neume_output::write_lilypond(&pattern, &args.output, &opts)?;
        }
        Format::Musicxml => {
            let part_name = if args.track_name.is_empty() {
                "neume"
            } else {
                args.track_name.as_str()
            };
            let opts = neume_output::MusicXmlOptions {
                part_name,
                part_id: "P1",
                divisions: args.ppq,
                ppq: args.ppq,
                bar_ticks: neume_core::ticks::BAR,
                work_title: "",
            };
            neume_output::write_musicxml(&pattern, &args.output, &opts)?;
        }
        Format::Rpp => {
            let voice_name = if args.track_name.is_empty() {
                "neume"
            } else {
                args.track_name.as_str()
            };
            let opts = neume_output::RppOptions {
                bpm: args.bpm,
                ppq: args.ppq,
                bar_ticks: neume_core::ticks::BAR,
                project_title: "neume",
            };
            neume_output::write_rpp(&[(voice_name, &pattern)], &args.output, &opts)?;
        }
    }

    Ok(())
}
