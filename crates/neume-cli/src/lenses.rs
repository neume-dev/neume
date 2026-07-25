//! `neume lenses` subcommand: enumerate the panproto-lens-backed
//! registry exposed by `neume_lens::default_registry()`.

use clap::{Args, Subcommand};

use crate::CliError;

/// Arguments for the `lenses` subcommand.
#[derive(Args, Debug)]
pub struct LensesArgs {
    /// Emit machine-readable JSON for list output.
    #[arg(long = "json", global = true)]
    pub json: bool,
    /// Sub-action.
    #[command(subcommand)]
    pub action: LensesAction,
}

/// Sub-actions of `neume lenses`.
#[derive(Subcommand, Debug)]
pub enum LensesAction {
    /// Print every registered lens name in lexicographic order.
    #[command(after_help = "EXAMPLES:\n  neume lenses list\n  neume lenses list --json")]
    List,
}

/// Dispatch `neume lenses`.
pub fn run(args: &LensesArgs) -> Result<(), CliError> {
    let stdout = std::io::stdout();
    let mut lock = stdout.lock();
    run_into(args, &mut lock)
}

/// Dispatch `neume lenses`, writing to a caller-provided sink.
pub fn run_into<W: std::io::Write>(args: &LensesArgs, out: &mut W) -> Result<(), CliError> {
    match &args.action {
        LensesAction::List => {
            let reg = neume_lens::default_registry();
            let names = reg.names();
            if args.json {
                writeln!(out, "{}", serde_json::to_string_pretty(&names)?)?;
            } else {
                for name in names {
                    writeln!(out, "{name}")?;
                }
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_json_is_a_sorted_string_array() {
        let mut out = Vec::new();
        run_into(
            &LensesArgs {
                json: true,
                action: LensesAction::List,
            },
            &mut out,
        )
        .unwrap();
        let names: Vec<String> = serde_json::from_slice(&out).unwrap();
        assert!(!names.is_empty());
        assert!(names.windows(2).all(|pair| pair[0] <= pair[1]));
    }
}
