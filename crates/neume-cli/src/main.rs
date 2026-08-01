//! Entry point for the `neume` command-line tool.
//!
//! All logic lives in `neume_cli::run`; this file exists only to wire
//! `clap`'s parser to the library and translate any [`CliError`] into
//! a non-zero exit code.

use clap::Parser;
use neume_cli::{Cli, CliError, DiagnosticFormat, run};

fn main() {
    let arguments = std::env::args_os().collect::<Vec<_>>();
    let requested_format = requested_diagnostic_format(&arguments);
    let cli = match Cli::try_parse_from(&arguments) {
        Ok(cli) => cli,
        Err(error) => {
            if matches!(
                error.kind(),
                clap::error::ErrorKind::DisplayHelp | clap::error::ErrorKind::DisplayVersion
            ) {
                error.exit();
            }
            let exit_code = error.exit_code();
            if requested_format == DiagnosticFormat::Json {
                eprintln!(
                    "{}",
                    serde_json::json!({
                        "schema_version": 1,
                        "record": "argument_error",
                        "kind": format!("{:?}", error.kind()).to_ascii_lowercase(),
                        "exit_code": exit_code,
                        "message": error.to_string(),
                    })
                );
            } else if let Err(print_error) = error.print() {
                eprintln!("error: {print_error}");
            }
            std::process::exit(exit_code);
        }
    };
    if let Err(err) = run(&cli) {
        // A `SilentExit` is a shell predicate result (for example
        // `history is-ancestor` reporting false): exit with the carried
        // code and print nothing so pipelines stay clean.
        if let CliError::SilentExit(code) = err {
            std::process::exit(code);
        }
        let exit_code = exit_code_for(&err);
        if cli.diagnostic_format == DiagnosticFormat::Json {
            eprintln!(
                "{}",
                serde_json::json!({
                    "schema_version": 1,
                    "record": "error",
                    "kind": err.kind(),
                    "exit_code": exit_code,
                    "message": err.to_string(),
                })
            );
        } else {
            eprintln!("error: {err}");
        }
        std::process::exit(exit_code);
    }
}

fn requested_diagnostic_format(arguments: &[std::ffi::OsString]) -> DiagnosticFormat {
    arguments
        .windows(2)
        .find_map(|pair| {
            (pair[0] == "--diagnostic-format" && pair[1] == "json")
                .then_some(DiagnosticFormat::Json)
        })
        .or_else(|| {
            arguments.iter().find_map(|argument| {
                (argument == "--diagnostic-format=json").then_some(DiagnosticFormat::Json)
            })
        })
        .unwrap_or(DiagnosticFormat::Text)
}

/// Map a [`CliError`] to a process exit status. This function is the
/// source of truth for the exit-code table in `book/src/reference/cli.md`;
/// update that table whenever a variant's code changes here. Success is
/// `0`; `1` is produced only by `SilentExit(1)` (a false shell
/// predicate).
fn exit_code_for(err: &CliError) -> i32 {
    match err {
        CliError::SilentExit(code) => *code,
        CliError::Io(_) => 2,
        CliError::Json(_) => 3,
        CliError::Midi(_) | CliError::MusicXml(_) => 4,
        CliError::ParseFailure => 5,
        CliError::UnknownGenre { .. }
        | CliError::UnknownRecipe { .. }
        | CliError::UnknownTuning { .. }
        | CliError::UnknownVoice { .. } => 6,
        CliError::ComposeRequiresNames | CliError::Compose(_) => 7,
        CliError::Schedule(_) | CliError::NoVoices | CliError::AmbiguousVoice { .. } => 8,
        CliError::FromProgram(_) => 9,
        CliError::Output(_) => 10,
        CliError::ImportResolution(_) => 11,
        CliError::Usage(_) => 12,
        CliError::Runtime(_) => 13,
        CliError::Plugin(_) => 14,
        CliError::ProjectSpecification(_) => 15,
    }
}

#[cfg(test)]
mod tests {
    use super::{exit_code_for, requested_diagnostic_format};
    use neume_cli::{CliError, DiagnosticFormat};

    /// One representative value per `CliError` variant paired with its
    /// documented exit code. This locks the `exit_code_for` mapping to
    /// the table in `book/src/reference/cli.md`: every variant appears
    /// exactly once and the produced code set matches the book.
    fn variant_codes() -> Vec<(CliError, i32)> {
        let io = || std::io::Error::other("x");
        vec![
            (CliError::SilentExit(1), 1),
            (CliError::Io(io()), 2),
            (
                CliError::Json(serde_json::from_str::<i32>("nope").unwrap_err()),
                3,
            ),
            (
                CliError::Midi(neume_output::MidiWriteError::PpqOutOfRange { ppq: 0 }),
                4,
            ),
            (CliError::MusicXml(neume_output::MusicXmlError::Io(io())), 4),
            (CliError::ParseFailure, 5),
            (
                CliError::UnknownGenre {
                    name: "x".to_owned(),
                },
                6,
            ),
            (
                CliError::UnknownRecipe {
                    name: "x".to_owned(),
                },
                6,
            ),
            (
                CliError::UnknownTuning {
                    name: "x".to_owned(),
                },
                6,
            ),
            (
                CliError::UnknownVoice {
                    name: "x".to_owned(),
                },
                6,
            ),
            (CliError::ComposeRequiresNames, 7),
            (CliError::Compose(neume_genres::ComposeError::Empty), 7),
            (
                CliError::Schedule(neume_dsl::ScheduleError::BadBpm {
                    got: "x".to_owned(),
                }),
                8,
            ),
            (CliError::NoVoices, 8),
            (
                CliError::AmbiguousVoice {
                    available: Vec::new(),
                },
                8,
            ),
            (CliError::FromProgram("x".to_owned()), 9),
            (CliError::Output("x".to_owned()), 10),
            (
                CliError::ImportResolution(neume_dsl::resolver::ResolverError::Parse {
                    path: std::path::PathBuf::from("x"),
                }),
                11,
            ),
            (CliError::Usage("x".to_owned()), 12),
            (CliError::Runtime("x".to_owned()), 13),
            (CliError::Plugin("x".to_owned()), 14),
            (
                CliError::ProjectSpecification(neume_project::ProjectError::InvalidField {
                    field: "x".to_owned(),
                    detail: "x".to_owned(),
                }),
                15,
            ),
        ]
    }

    #[test]
    fn diagnostic_format_is_detected_before_clap_parses_the_command() {
        let split =
            ["neume", "--diagnostic-format", "json", "bad-command"].map(std::ffi::OsString::from);
        assert_eq!(requested_diagnostic_format(&split), DiagnosticFormat::Json);
        let joined =
            ["neume", "--diagnostic-format=json", "bad-command"].map(std::ffi::OsString::from);
        assert_eq!(requested_diagnostic_format(&joined), DiagnosticFormat::Json);
    }

    #[test]
    fn every_variant_maps_to_its_documented_code() {
        for (err, code) in variant_codes() {
            assert_eq!(exit_code_for(&err), code, "wrong code for {err:?}");
        }
    }

    #[test]
    fn documented_code_set_is_complete_and_unique() {
        let mut codes: Vec<i32> = variant_codes().into_iter().map(|(_, c)| c).collect();
        codes.sort_unstable();
        codes.dedup();
        // The full set of error exit codes the book table documents.
        // Success (0) is not an error variant, so it is absent here.
        assert_eq!(
            codes,
            vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]
        );
    }
}
