//! `neume tunings` registry inspection and Scala import.

use std::path::PathBuf;

use clap::{Args, Subcommand};
use neume_synth::TuningTable;

use crate::CliError;

/// `neume tunings` arguments.
#[derive(Args, Debug)]
pub struct TuningsArgs {
    /// Registry or import action.
    #[command(subcommand)]
    pub action: TuningsAction,
}

/// Tuning-table actions.
#[derive(Subcommand, Debug)]
pub enum TuningsAction {
    /// List canonical built-in tuning names.
    #[command(after_help = "EXAMPLES:\n  neume tunings list")]
    List,
    /// Print one built-in table as JSON.
    #[command(after_help = "EXAMPLES:\n  neume tunings show sruti_22")]
    Show {
        /// Tuning-table registry key.
        name: String,
    },
    /// Parse a Scala `.scl` file and print the resulting table as JSON.
    #[command(
        after_help = "EXAMPLES:\n  neume tunings import scale.scl\n  neume tunings import scale.scl --name custom"
    )]
    Import {
        /// Scala scale file.
        path: PathBuf,
        /// Override the table name (defaults to the file stem).
        #[arg(long)]
        name: Option<String>,
    },
}

/// Run the `tunings` subcommand.
pub fn run(args: &TuningsArgs) -> Result<(), CliError> {
    let stdout = std::io::stdout();
    let mut lock = stdout.lock();
    run_into(args, &mut lock)
}

/// Run the command into a caller-selected output sink.
pub fn run_into<W: std::io::Write>(args: &TuningsArgs, out: &mut W) -> Result<(), CliError> {
    match &args.action {
        TuningsAction::List => {
            let mut names = TuningTable::names().to_vec();
            names.sort_unstable();
            for name in names {
                writeln!(out, "{name}")?;
            }
        }
        TuningsAction::Show { name } => {
            let table = TuningTable::named(name)
                .ok_or_else(|| CliError::UnknownTuning { name: name.clone() })?;
            writeln!(out, "{}", serde_json::to_string_pretty(&table)?)?;
        }
        TuningsAction::Import { path, name } => {
            let source = std::fs::read_to_string(path)?;
            let fallback_name = path
                .file_stem()
                .and_then(std::ffi::OsStr::to_str)
                .unwrap_or("scala_import");
            let table = parse_scl(&source, name.as_deref().unwrap_or(fallback_name))
                .map_err(CliError::Usage)?;
            writeln!(out, "{}", serde_json::to_string_pretty(&table)?)?;
        }
    }
    Ok(())
}

/// Parse Scala scale text into a [`TuningTable`].
///
/// Scala files omit unison and conventionally include the period as their
/// final entry. Ratio entries (`3/2`, or integer `2`) and decimal-cent
/// entries are both accepted.
pub fn parse_scl(source: &str, name: &str) -> Result<TuningTable, String> {
    neume_foreign::scl_to_tuning(source.as_bytes())
        .map(|table| table.with_name(name))
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PYTHAGOREAN: &str = "\
! seven-note example
Pythagorean heptatonic
7
203.910
407.820
498.045
701.955
905.865
1109.775
2/1
";

    #[test]
    fn scala_import_inserts_unison_and_uses_final_period() {
        let table = parse_scl(PYTHAGOREAN, "pythagorean_scl").unwrap();
        assert_eq!(table.name, "pythagorean_scl");
        assert_eq!(table.cents.len(), 7);
        assert!(table.cents[0].abs() < f64::EPSILON);
        assert!((table.cents[4] - 701.955).abs() < 0.001);
        assert!((table.period_cents - 1200.0).abs() < 0.001);
    }

    #[test]
    fn scala_import_uses_canonical_inline_comment_handling() {
        let source = "commented\n2 ! interval count\n700.0 ! fifth\n2/1 ! octave\n";
        let table = parse_scl(source, "commented").unwrap();
        assert_eq!(table.name, "commented");
        assert_eq!(table.cents, vec![0.0, 700.0]);
        assert!((table.period_cents - 1200.0).abs() < f64::EPSILON);
    }

    #[test]
    fn list_and_show_share_the_tuning_registry() {
        let mut listed = Vec::new();
        run_into(
            &TuningsArgs {
                action: TuningsAction::List,
            },
            &mut listed,
        )
        .unwrap();
        let listed = String::from_utf8(listed).unwrap();
        assert!(listed.lines().any(|name| name == "sruti_22"));

        let mut shown = Vec::new();
        run_into(
            &TuningsArgs {
                action: TuningsAction::Show {
                    name: "24edo".into(),
                },
            },
            &mut shown,
        )
        .unwrap();
        let table: TuningTable = serde_json::from_slice(&shown).unwrap();
        assert_eq!(table.cents.len(), 24);
    }

    #[test]
    fn malformed_scala_count_is_rejected() {
        assert!(parse_scl("broken\n2\n100.0\n", "broken").is_err());
    }
}
