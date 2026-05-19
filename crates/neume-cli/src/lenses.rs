//! `neume lenses` subcommand: enumerate the panproto-lens-backed
//! registry exposed by `neume_lens::default_registry()`.

use clap::{Args, Subcommand};

use crate::CliError;

/// Arguments for the `lenses` subcommand.
#[derive(Args, Debug)]
pub struct LensesArgs {
    /// Sub-action.
    #[command(subcommand)]
    pub action: LensesAction,
}

/// Sub-actions of `neume lenses`.
#[derive(Subcommand, Debug)]
pub enum LensesAction {
    /// Print every registered lens name in lexicographic order.
    List,
}

/// Dispatch `neume lenses`.
pub fn run(args: &LensesArgs) -> Result<(), CliError> {
    match &args.action {
        LensesAction::List => {
            let reg = neume_lens::default_registry();
            for name in reg.names() {
                println!("{name}");
            }
            Ok(())
        }
    }
}
