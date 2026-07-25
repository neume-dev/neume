//! Grouped `.neume-project` snapshot commands.

use clap::{Args, Subcommand};

use crate::CliError;

/// Arguments for the `neume project` noun group.
#[derive(Args, Debug)]
pub struct ProjectArgs {
    /// Project snapshot action.
    #[command(subcommand)]
    pub action: ProjectCommand,
}

/// Actions available under `neume project`.
#[derive(Subcommand, Debug)]
pub enum ProjectCommand {
    /// Capture a `.neu` file's default project state.
    #[command(
        after_help = "EXAMPLES:\n  neume project save song.neu\n  neume project save song.neu --output song.neume-project"
    )]
    Save(crate::save_project::SaveProjectArgs),
    /// Load and apply a `.neume-project` file.
    #[command(after_help = "EXAMPLES:\n  neume project load song.neume-project")]
    Load(crate::load_project::LoadProjectArgs),
    /// Print a human-readable diff between two project files.
    #[command(
        after_help = "EXAMPLES:\n  neume project diff before.neume-project after.neume-project"
    )]
    Diff(crate::diff_project::DiffProjectArgs),
}

/// Dispatch a grouped project action to the shared flat-command handlers.
pub fn run(args: &ProjectArgs) -> Result<(), CliError> {
    match &args.action {
        ProjectCommand::Save(args) => crate::save_project::run(args),
        ProjectCommand::Load(args) => crate::load_project::run(args),
        ProjectCommand::Diff(args) => crate::diff_project::run(args),
    }
}
