//! `neume recipes` subcommand.
//!
//! Surfaces every per-axis recipe registry plus the groove-template
//! and position-pattern overlay registries that ship inside
//! [`neume_genres`].

use clap::{Args, Subcommand, ValueEnum};

use crate::CliError;

/// Recipe registry namespaces exposed on the CLI.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum Axis {
    /// Pitch-axis Features recipes.
    Pitch,
    /// Rhythm-axis Features recipes.
    Rhythm,
    /// Form-axis Features recipes.
    Form,
    /// Motif-axis Features recipes.
    Motif,
    /// Interaction-axis Features recipes.
    Interaction,
    /// Timbre-axis Features recipes.
    Timbre,
    /// Space-axis Features recipes.
    Space,
    /// Control-axis Features recipes.
    Control,
    /// Groove-axis Features recipes.
    Groove,
    /// Pattern-position groove templates (timing/velocity overlays).
    GrooveTemplates,
}

/// `neume recipes` arguments.
#[derive(Args, Debug)]
pub struct RecipesArgs {
    /// Which recipe registry to act on.
    #[arg(short = 'a', long = "axis", value_enum)]
    pub axis: Axis,
    /// What to do with that registry.
    #[command(subcommand)]
    pub action: RecipesAction,
}

/// `neume recipes` actions.
#[derive(Subcommand, Debug)]
pub enum RecipesAction {
    /// List every recipe name in the chosen registry.
    List,
    /// Print one recipe's JSON representation.
    Show {
        /// Recipe identifier.
        name: String,
    },
}

fn list_or_show<T: serde::Serialize>(
    action: &RecipesAction,
    names: Vec<&'static str>,
    lookup: impl Fn(&str) -> Option<T>,
) -> Result<(), CliError> {
    match action {
        RecipesAction::List => {
            let mut sorted = names;
            sorted.sort_unstable();
            for name in sorted {
                println!("{name}");
            }
        }
        RecipesAction::Show { name } => {
            let value =
                lookup(name).ok_or_else(|| CliError::UnknownRecipe { name: name.clone() })?;
            let json = serde_json::to_string_pretty(&value)?;
            println!("{json}");
        }
    }
    Ok(())
}

/// Run the `recipes` subcommand.
pub fn run(args: &RecipesArgs) -> Result<(), CliError> {
    match args.axis {
        Axis::Pitch => list_or_show(
            &args.action,
            neume_genres::PITCH_RECIPES.keys().copied().collect(),
            |n| neume_genres::pitch_recipe(n).cloned(),
        ),
        Axis::Rhythm => list_or_show(
            &args.action,
            neume_genres::RHYTHM_RECIPES.keys().copied().collect(),
            |n| neume_genres::rhythm_recipe(n).cloned(),
        ),
        Axis::Form => list_or_show(
            &args.action,
            neume_genres::FORM_RECIPES.keys().copied().collect(),
            |n| neume_genres::form_recipe(n).cloned(),
        ),
        Axis::Motif => list_or_show(
            &args.action,
            neume_genres::MOTIF_RECIPES.keys().copied().collect(),
            |n| neume_genres::motif_recipe(n).cloned(),
        ),
        Axis::Interaction => list_or_show(
            &args.action,
            neume_genres::INTERACTION_RECIPES.keys().copied().collect(),
            |n| neume_genres::interaction_recipe(n).cloned(),
        ),
        Axis::Timbre => list_or_show(
            &args.action,
            neume_genres::TIMBRE_RECIPES.keys().copied().collect(),
            |n| neume_genres::timbre_recipe(n).cloned(),
        ),
        Axis::Space => list_or_show(
            &args.action,
            neume_genres::SPACE_RECIPES.keys().copied().collect(),
            |n| neume_genres::space_recipe(n).cloned(),
        ),
        Axis::Control => list_or_show(
            &args.action,
            neume_genres::CONTROL_RECIPES.keys().copied().collect(),
            |n| neume_genres::control_recipe(n).cloned(),
        ),
        Axis::Groove => list_or_show(
            &args.action,
            neume_genres::GROOVE_RECIPES.keys().copied().collect(),
            |n| neume_genres::groove_recipe(n).cloned(),
        ),
        Axis::GrooveTemplates => list_or_show(
            &args.action,
            neume_genres::GROOVE_TEMPLATES.keys().copied().collect(),
            |n| neume_genres::groove_template(n).cloned(),
        ),
    }
}
