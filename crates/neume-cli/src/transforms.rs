//! `neume transforms` subcommand: enumerate registered pattern transforms.

use clap::{Args, Subcommand};

use crate::CliError;

/// Arguments for the `transforms` subcommand.
#[derive(Args, Debug)]
pub struct TransformsArgs {
    /// Emit machine-readable JSON for list output.
    #[arg(long = "json", global = true)]
    pub json: bool,
    /// Sub-action.
    #[command(subcommand)]
    pub action: TransformsAction,
}

/// Sub-actions of `neume transforms`.
#[derive(Subcommand, Debug)]
pub enum TransformsAction {
    /// Print every registered transform name in lexicographic order.
    #[command(after_help = "EXAMPLES:\n  neume transforms list\n  neume transforms list --json")]
    List,
}

/// Dispatch `neume transforms`.
pub fn run(args: &TransformsArgs) -> Result<(), CliError> {
    let stdout = std::io::stdout();
    let mut lock = stdout.lock();
    run_into(args, &mut lock)
}

/// Dispatch `neume transforms`, writing to a caller-provided sink.
pub fn run_into<W: std::io::Write>(args: &TransformsArgs, out: &mut W) -> Result<(), CliError> {
    match &args.action {
        TransformsAction::List => {
            let reg = neume_pattern_transform::default_registry();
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
            &TransformsArgs {
                json: true,
                action: TransformsAction::List,
            },
            &mut out,
        )
        .unwrap();
        let names: Vec<String> = serde_json::from_slice(&out).unwrap();
        assert!(!names.is_empty());
        assert!(names.windows(2).all(|pair| pair[0] <= pair[1]));
    }
}
