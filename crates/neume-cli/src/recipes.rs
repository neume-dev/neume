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

fn list_or_show<T: serde::Serialize, W: std::io::Write>(
    action: &RecipesAction,
    names: Vec<&'static str>,
    lookup: impl Fn(&str) -> Option<T>,
    out: &mut W,
) -> Result<(), CliError> {
    match action {
        RecipesAction::List => {
            let mut sorted = names;
            sorted.sort_unstable();
            for name in sorted {
                writeln!(out, "{name}")?;
            }
        }
        RecipesAction::Show { name } => {
            let value =
                lookup(name).ok_or_else(|| CliError::UnknownRecipe { name: name.clone() })?;
            let json = serde_json::to_string_pretty(&value)?;
            writeln!(out, "{json}")?;
        }
    }
    Ok(())
}

/// Run the `recipes` subcommand, writing its output to stdout.
pub fn run(args: &RecipesArgs) -> Result<(), CliError> {
    let stdout = std::io::stdout();
    let mut lock = stdout.lock();
    run_into(args, &mut lock)
}

/// Run the `recipes` subcommand, writing its output to `out`. The
/// caller chooses the sink so unit tests can capture exact bytes
/// without shelling out to the binary.
pub fn run_into<W: std::io::Write>(args: &RecipesArgs, out: &mut W) -> Result<(), CliError> {
    match args.axis {
        Axis::Pitch => list_or_show(
            &args.action,
            neume_genres::PITCH_RECIPES.keys().copied().collect(),
            |n| neume_genres::pitch_recipe(n).cloned(),
            out,
        ),
        Axis::Rhythm => list_or_show(
            &args.action,
            neume_genres::RHYTHM_RECIPES.keys().copied().collect(),
            |n| neume_genres::rhythm_recipe(n).cloned(),
            out,
        ),
        Axis::Form => list_or_show(
            &args.action,
            neume_genres::FORM_RECIPES.keys().copied().collect(),
            |n| neume_genres::form_recipe(n).cloned(),
            out,
        ),
        Axis::Motif => list_or_show(
            &args.action,
            neume_genres::MOTIF_RECIPES.keys().copied().collect(),
            |n| neume_genres::motif_recipe(n).cloned(),
            out,
        ),
        Axis::Interaction => list_or_show(
            &args.action,
            neume_genres::INTERACTION_RECIPES.keys().copied().collect(),
            |n| neume_genres::interaction_recipe(n).cloned(),
            out,
        ),
        Axis::Timbre => list_or_show(
            &args.action,
            neume_genres::TIMBRE_RECIPES.keys().copied().collect(),
            |n| neume_genres::timbre_recipe(n).cloned(),
            out,
        ),
        Axis::Space => list_or_show(
            &args.action,
            neume_genres::SPACE_RECIPES.keys().copied().collect(),
            |n| neume_genres::space_recipe(n).cloned(),
            out,
        ),
        Axis::Control => list_or_show(
            &args.action,
            neume_genres::CONTROL_RECIPES.keys().copied().collect(),
            |n| neume_genres::control_recipe(n).cloned(),
            out,
        ),
        Axis::Groove => list_or_show(
            &args.action,
            neume_genres::GROOVE_RECIPES.keys().copied().collect(),
            |n| neume_genres::groove_recipe(n).cloned(),
            out,
        ),
        Axis::GrooveTemplates => list_or_show(
            &args.action,
            neume_genres::GROOVE_TEMPLATES.keys().copied().collect(),
            |n| neume_genres::groove_template(n).cloned(),
            out,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn capture(axis: Axis, action: RecipesAction) -> (Result<(), CliError>, String) {
        let mut buf: Cursor<Vec<u8>> = Cursor::new(Vec::new());
        let r = run_into(&RecipesArgs { axis, action }, &mut buf);
        let s = String::from_utf8(buf.into_inner()).expect("utf-8");
        (r, s)
    }

    #[test]
    fn list_is_sorted_alphabetically() {
        let (r, s) = capture(Axis::Groove, RecipesAction::List);
        r.expect("list ok");
        let lines: Vec<&str> = s.lines().collect();
        assert!(!lines.is_empty());
        let mut sorted = lines.clone();
        sorted.sort_unstable();
        assert_eq!(lines, sorted, "{s}");
    }

    #[test]
    fn list_groove_axis_contains_known_recipes() {
        let (r, s) = capture(Axis::Groove, RecipesAction::List);
        r.expect("list ok");
        assert!(s.contains("swing"), "{s}");
        assert!(s.contains("shuffle"), "{s}");
    }

    #[test]
    fn list_groove_templates_axis_contains_known_template() {
        let (r, s) = capture(Axis::GrooveTemplates, RecipesAction::List);
        r.expect("list ok");
        assert!(s.contains("deep_tech"), "{s}");
    }

    #[test]
    fn show_groove_template_emits_timing_and_velocity_fields() {
        let (r, s) = capture(
            Axis::GrooveTemplates,
            RecipesAction::Show {
                name: "deep_tech".to_owned(),
            },
        );
        r.expect("show ok");
        assert!(s.contains("\"timing\""), "{s}");
        assert!(s.contains("\"velocity\""), "{s}");
    }

    #[test]
    fn show_unknown_recipe_returns_typed_error() {
        let (r, _s) = capture(
            Axis::Groove,
            RecipesAction::Show {
                name: "no_such_recipe".to_owned(),
            },
        );
        match r {
            Err(CliError::UnknownRecipe { name }) => assert_eq!(name, "no_such_recipe"),
            other => panic!("expected UnknownRecipe, got {other:?}"),
        }
    }

    /// Smoke-test every axis: each registry must produce a
    /// non-empty list. This guards against future additions /
    /// renames silently dropping a registry.
    #[test]
    fn every_axis_list_is_non_empty() {
        for axis in [
            Axis::Pitch,
            Axis::Rhythm,
            Axis::Form,
            Axis::Motif,
            Axis::Interaction,
            Axis::Timbre,
            Axis::Space,
            Axis::Control,
            Axis::Groove,
            Axis::GrooveTemplates,
        ] {
            let (r, s) = capture(axis, RecipesAction::List);
            r.expect("list ok");
            assert!(!s.is_empty(), "axis {axis:?} has empty registry");
        }
    }
}
