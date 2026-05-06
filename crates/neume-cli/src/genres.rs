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
    /// Compose a chain of named genres by colimit pushout and print
    /// the resulting JSON.
    Compose {
        /// Genre identifiers to compose; order matters under the
        /// `take_right` default conflict policy.
        names: Vec<String>,
        /// Optional name for the composed result; default is
        /// `"<a> + <b> + <c>"`.
        #[arg(short = 'n', long = "name")]
        result_name: Option<String>,
        /// Optional conflict-policy name (`take_left`, `take_right`,
        /// `mean_numeric`, `min_numeric`, `max_numeric`, `error`).
        #[arg(short = 'p', long = "policy")]
        policy: Option<String>,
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
        GenresAction::Compose {
            names,
            result_name,
            policy,
        } => {
            if names.is_empty() {
                return Err(CliError::ComposeRequiresNames);
            }
            let refs: Vec<&str> = names.iter().map(String::as_str).collect();
            let composed =
                neume_genres::compose_genres(&refs, result_name.as_deref(), policy.as_deref())?;
            let json = serde_json::to_string_pretty(&composed)?;
            println!("{json}");
        }
    }
    Ok(())
}
