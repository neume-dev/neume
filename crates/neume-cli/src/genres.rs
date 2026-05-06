//! `neume genres` subcommand.
//!
//! Surfaces the [`neume_genres::GENRES`] registry: list every named
//! genre or print the JSON representation of one specific genre.

use clap::{Args, Subcommand};

use crate::CliError;

/// `neume genres` arguments.
#[derive(Args, Debug)]
pub struct GenresArgs {
    /// What to do with the genre registry.
    #[command(subcommand)]
    pub action: GenresAction,
}

/// The set of `neume genres` actions.
#[derive(Subcommand, Debug)]
pub enum GenresAction {
    /// List every named genre, sorted.
    List,
    /// Print one genre's JSON representation.
    Show {
        /// Genre identifier.
        name: String,
    },
}

/// Run the `genres` subcommand.
pub fn run(args: &GenresArgs) -> Result<(), CliError> {
    match &args.action {
        GenresAction::List => {
            for name in neume_genres::list_genres() {
                println!("{name}");
            }
        }
        GenresAction::Show { name } => {
            let genre = neume_genres::genre(name)
                .ok_or_else(|| CliError::UnknownGenre { name: name.clone() })?;
            let json = serde_json::to_string_pretty(&genre)?;
            println!("{json}");
        }
    }
    Ok(())
}
