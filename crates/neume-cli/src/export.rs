//! `neume export` subcommand.
//!
//! Loads either a `.neu` source (schedules it to one or more
//! patterns) or a JSON-shaped [`neume_core::Pattern`] and writes the
//! result as MIDI, LilyPond, MusicXML, or a Reaper project file.

use std::io::Read;
use std::path::{Path, PathBuf};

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
    /// Input file: either `.neu` source or a JSON-shaped Pattern.
    /// Use `-` for stdin (forces JSON input).
    #[arg(short = 'i', long = "input")]
    pub input: String,
    /// Destination file path.
    #[arg(short = 'o', long = "output")]
    pub output: PathBuf,
    /// Output format.
    #[arg(short = 'f', long = "format", value_enum)]
    pub format: Format,
    /// Tempo in BPM. Overrides any `@bpm` directive in `.neu` input.
    #[arg(long = "bpm")]
    pub bpm: Option<f64>,
    /// Pulses per quarter. Overrides any `@ppq` directive in `.neu` input.
    #[arg(long = "ppq")]
    pub ppq: Option<u32>,
    /// Track or staff name; for `.neu` input, names the voice to export.
    /// Required when a `.neu` file declares more than one voice.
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
    let source = read_input(&args.input)?;
    let path = if args.input == "-" {
        None
    } else {
        Some(Path::new(&args.input))
    };
    let is_neu = path.is_some_and(|p| p.extension().is_some_and(|e| e == "neu"));

    let (pattern, bpm, ppq, track_name) = if is_neu {
        load_from_neu(&source, args)?
    } else {
        let pat: Pattern = serde_json::from_str(&source)?;
        let bpm = args.bpm.unwrap_or(120.0);
        let ppq = args.ppq.unwrap_or(480);
        let name = if args.track_name.is_empty() {
            String::new()
        } else {
            args.track_name.clone()
        };
        (pat, bpm, ppq, name)
    };

    emit(&pattern, args, bpm, ppq, &track_name)
}

fn load_from_neu(
    source: &str,
    args: &ExportArgs,
) -> Result<(Pattern, f64, u32, String), CliError> {
    let prog = neume_dsl::parse(source).map_err(|_| CliError::ParseFailure)?;
    let sched = neume_dsl::schedule(&prog).map_err(CliError::Schedule)?;
    let bpm = args.bpm.unwrap_or(sched.bpm);
    let ppq = args.ppq.unwrap_or(sched.ppq);
    let voice_keys: Vec<&str> = sched.voices.keys().map(String::as_str).collect();
    if voice_keys.is_empty() {
        return Err(CliError::NoVoices);
    }
    let chosen: &str = if args.track_name.is_empty() {
        if voice_keys.len() == 1 {
            voice_keys[0]
        } else {
            return Err(CliError::AmbiguousVoice {
                available: voice_keys.iter().map(|s| (*s).to_owned()).collect(),
            });
        }
    } else {
        args.track_name.as_str()
    };
    let pattern = sched
        .voices
        .get(chosen)
        .cloned()
        .ok_or_else(|| CliError::UnknownVoice {
            name: chosen.to_owned(),
        })?;
    Ok((pattern, bpm, ppq, chosen.to_owned()))
}

fn emit(
    pattern: &Pattern,
    args: &ExportArgs,
    bpm: f64,
    ppq: u32,
    track_name: &str,
) -> Result<(), CliError> {
    match args.format {
        Format::Midi => {
            neume_output::write_midi(pattern, &args.output, bpm, ppq, track_name, &[])?;
        }
        Format::Lilypond => {
            let staff = if track_name.is_empty() {
                "neume"
            } else {
                track_name
            };
            let opts = neume_output::LilyPondOptions {
                staff_name: staff,
                bpm,
                ppq,
                bar_ticks: neume_core::ticks::BAR,
                title: "",
            };
            neume_output::write_lilypond(pattern, &args.output, &opts)?;
        }
        Format::Musicxml => {
            let part_name = if track_name.is_empty() {
                "neume"
            } else {
                track_name
            };
            let opts = neume_output::MusicXmlOptions {
                part_name,
                part_id: "P1",
                divisions: ppq,
                ppq,
                bar_ticks: neume_core::ticks::BAR,
                work_title: "",
            };
            neume_output::write_musicxml(pattern, &args.output, &opts)?;
        }
        Format::Rpp => {
            let voice_name = if track_name.is_empty() {
                "neume"
            } else {
                track_name
            };
            let opts = neume_output::RppOptions {
                bpm,
                ppq,
                bar_ticks: neume_core::ticks::BAR,
                project_title: "neume",
            };
            neume_output::write_rpp(&[(voice_name, pattern)], &args.output, &opts)?;
        }
    }
    Ok(())
}
