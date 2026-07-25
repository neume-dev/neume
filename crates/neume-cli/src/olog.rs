//! `neume olog` subcommand: inspect the workspace's olog of bundled
//! schemas and theories.
//!
//! The default source is the union of every neume-core Schema (the
//! "data" view of the workspace). Passing `--theories` adds the
//! projections of every bundled neume-cat Theory (the "structure"
//! view). Output formats:
//!
//! - `dot`: emit Graphviz DOT to stdout
//! - `concepts`: emit one concept id per line, lexicographically

use clap::{Args, Subcommand};

use neume_core::{
    album_schema, annotated_midi_event_schema, articulation_schema, composition_schema,
    direction_schema, dynamic_schema, dynamic_timeline_schema, event_decoration_schema,
    midi_event_schema, pattern_schema, pitch_bend_event_schema, sample_bank_ref_schema,
    section_metadata_schema, section_schema, side_schema, time_pattern_schema,
    timeline_meter_schema, voice_schema,
};
use neume_olog::{Olog, olog_union, to_dot};

use crate::CliError;

/// Arguments for the `olog` subcommand.
#[derive(Args, Debug)]
pub struct OlogArgs {
    /// Sub-action: `dot` or `concepts`.
    #[command(subcommand)]
    pub action: OlogAction,
}

/// Sub-actions of `neume olog`.
#[derive(Subcommand, Debug)]
pub enum OlogAction {
    /// Emit Graphviz DOT for the olog to stdout.
    #[command(
        after_help = "EXAMPLES:\n  neume olog dot\n  neume olog dot --theories --root midi_event"
    )]
    Dot(OlogDotArgs),
    /// Emit one concept id per line (lexicographically sorted).
    #[command(after_help = "EXAMPLES:\n  neume olog concepts\n  neume olog concepts --theories")]
    Concepts(OlogScopeArgs),
    /// Emit the shortest directed concept path from `--from` to
    /// `--to`, one concept id per line. Empty stdout if no path.
    #[command(
        after_help = "EXAMPLES:\n  neume olog path --from composition --to midi_event\n  neume olog path --theories --from group --to identity"
    )]
    Path(OlogPathArgs),
}

/// Shared scope flags for olog sub-actions.
#[derive(Args, Debug)]
pub struct OlogScopeArgs {
    /// Include theory projections (Group, Monad, Operad, ...) in
    /// addition to the data schemas.
    #[arg(long)]
    pub theories: bool,
}

/// Arguments for `olog dot`: scope flags plus an optional root for
/// slice-category projection.
#[derive(Args, Debug)]
pub struct OlogDotArgs {
    /// Include theory projections in the olog source.
    #[arg(long)]
    pub theories: bool,
    /// Restrict the output to the sub-olog reachable from this
    /// concept (the slice category at the named root).
    #[arg(long)]
    pub root: Option<String>,
}

/// Arguments for `olog path`.
#[derive(Args, Debug)]
pub struct OlogPathArgs {
    /// Include theory projections in the olog source.
    #[arg(long)]
    pub theories: bool,
    /// Path source concept id.
    #[arg(long)]
    pub from: String,
    /// Path target concept id.
    #[arg(long)]
    pub to: String,
}

/// Dispatch `neume olog`.
pub fn run(args: &OlogArgs) -> Result<(), CliError> {
    match &args.action {
        OlogAction::Dot(a) => {
            let mut olog = build_workspace_olog(a.theories)?;
            if let Some(root) = &a.root {
                olog = olog
                    .rooted_at(root)
                    .map_err(|e| CliError::Output(format!("rooted_at: {e}")))?;
            }
            print!("{}", to_dot(&olog));
            Ok(())
        }
        OlogAction::Concepts(scope) => {
            let olog = build_workspace_olog(scope.theories)?;
            let mut names: Vec<String> =
                olog.concepts().map(|v| v.id.as_str().to_owned()).collect();
            names.sort();
            for n in names {
                println!("{n}");
            }
            Ok(())
        }
        OlogAction::Path(a) => {
            let olog = build_workspace_olog(a.theories)?;
            if let Some(path) = olog.shortest_directed_path(&a.from, &a.to) {
                for name in path {
                    println!("{}", name.as_str());
                }
            }
            Ok(())
        }
    }
}

fn build_workspace_olog(include_theories: bool) -> Result<Olog, CliError> {
    let schema_factories: &[fn() -> _] = &[
        midi_event_schema,
        pitch_bend_event_schema,
        annotated_midi_event_schema,
        pattern_schema,
        voice_schema,
        section_schema,
        composition_schema,
        album_schema,
        timeline_meter_schema,
        side_schema,
        articulation_schema,
        event_decoration_schema,
        direction_schema,
        dynamic_schema,
        dynamic_timeline_schema,
        sample_bank_ref_schema,
        section_metadata_schema,
        time_pattern_schema,
    ];

    let mut schemas = Vec::new();
    for f in schema_factories {
        let s = f().map_err(|e| CliError::Output(format!("schema build: {e}")))?;
        schemas.push(s);
    }
    let mut olog = olog_union(schemas).map_err(|e| CliError::Output(format!("olog union: {e}")))?;

    if include_theories {
        use neume_cat::theories;
        let theory_list = [
            theories::group::theory(),
            theories::group_action::theory(),
            theories::gis::theory(),
            theories::groupoid::theory(),
            theories::lattice::theory(),
            theories::cyclic_tower::theory(),
            theories::default_merge::theory(),
            theories::ensemble_operad::theory(),
            theories::temporal_media_algebra::theory(),
            theories::functor::theory(),
            theories::monad::theory(),
            theories::comonad::theory(),
            theories::applicative::theory(),
            theories::articulation::theory(),
            theories::coalgebra::theory(),
            theories::dynamics::theory(),
            theories::sample_bank::theory(),
            theories::section_metadata::theory(),
            theories::time_pattern::theory(),
            theories::timeline_meter::theory(),
        ];
        for th in &theory_list {
            let projected = Olog::from_theory(th);
            olog = olog
                .union(projected)
                .map_err(|e| CliError::Output(format!("theory olog: {e}")))?;
        }
    }

    Ok(olog)
}
