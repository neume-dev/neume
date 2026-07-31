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
        // A `SilentExit` is a shell predicate result (for example
        // `history is-ancestor` reporting false): exit with the carried
        // code and print nothing so pipelines stay clean.
        if let CliError::SilentExit(code) = err {
            std::process::exit(code);
        }
        eprintln!("error: {err}");
        std::process::exit(exit_code_for(&err));
    }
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
    use super::exit_code_for;
    use neume_cli::CliError;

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
