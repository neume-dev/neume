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

use std::path::PathBuf;

use clap::{Args, Subcommand, ValueEnum};

use neume_core::{
    album_schema, annotated_midi_event_schema, articulation_schema, composition_schema,
    direction_schema, dynamic_schema, dynamic_timeline_schema, event_decoration_schema,
    midi_event_schema, pattern_schema, pitch_bend_event_schema, sample_bank_ref_schema,
    section_metadata_schema, section_schema, side_schema, time_pattern_schema,
    timeline_meter_schema, voice_schema,
};
use neume_olog::{
    ArchitectureQuery, Olog, architecture_olog, architecture_query_path,
    competing_analysis_regions, explain_doubling, introducing_transform, olog_union,
    operation_packages, realizing_entities, to_dot,
};
use neume_realize::{RealizationRequest, RealizationResult};
use neume_structure::{AnalysisOverlay, EntityId};

use crate::{CliError, inspect::read_json};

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
    /// Execute a named path through the generalized architecture schemas.
    #[command(
        name = "architecture-path",
        after_help = "EXAMPLES:\n  neume olog architecture-path realization-to-provenance"
    )]
    ArchitecturePath(OlogArchitecturePathArgs),
    /// Query canonical analysis or realization instances by stable identity.
    #[command(subcommand)]
    Query(OlogInstanceQuery),
}

/// Shared scope flags for olog sub-actions.
#[derive(Args, Debug)]
pub struct OlogScopeArgs {
    /// Include theory projections (Group, Monad, Operad, ...) in
    /// addition to the data schemas.
    #[arg(long)]
    pub theories: bool,
    /// Select the generalized identity/context/structure/analysis/transform/
    /// realization/package architecture instead of materialized core data
    /// schemas.
    #[arg(long, conflicts_with = "theories")]
    pub architecture: bool,
}

/// Arguments for `olog dot`: scope flags plus an optional root for
/// slice-category projection.
#[derive(Args, Debug)]
pub struct OlogDotArgs {
    /// Include theory projections in the olog source.
    #[arg(long)]
    pub theories: bool,
    /// Select the generalized architecture projection.
    #[arg(long, conflicts_with = "theories")]
    pub architecture: bool,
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
    /// Select the generalized architecture projection.
    #[arg(long, conflicts_with = "theories")]
    pub architecture: bool,
    /// Path source concept id.
    #[arg(long)]
    pub from: String,
    /// Path target concept id.
    #[arg(long)]
    pub to: String,
}

/// Arguments for a named generalized-architecture path.
#[derive(Args, Debug)]
pub struct OlogArchitecturePathArgs {
    /// Canonical relationship to traverse.
    #[arg(value_enum)]
    pub query: OlogArchitecturePath,
}

/// Named schema relationships exposed by the architecture projection.
#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum OlogArchitecturePath {
    /// Musical context to selected model data.
    ContextToModel,
    /// Analysis to its provenance data.
    AnalysisToProvenance,
    /// Transform trace step to its package data.
    TransformStepToPackage,
    /// Realization result to correspondence.
    RealizationToCorrespondence,
    /// Realization result to provenance.
    RealizationToProvenance,
    /// Registry snapshot to package projection.
    RegistryToPackage,
}

impl From<OlogArchitecturePath> for ArchitectureQuery {
    fn from(value: OlogArchitecturePath) -> Self {
        match value {
            OlogArchitecturePath::ContextToModel => Self::ContextToModel,
            OlogArchitecturePath::AnalysisToProvenance => Self::AnalysisToProvenance,
            OlogArchitecturePath::TransformStepToPackage => Self::TransformStepToPackage,
            OlogArchitecturePath::RealizationToCorrespondence => Self::RealizationToCorrespondence,
            OlogArchitecturePath::RealizationToProvenance => Self::RealizationToProvenance,
            OlogArchitecturePath::RegistryToPackage => Self::RegistryToPackage,
        }
    }
}

/// Concrete structural queries over canonical JSON carriers.
#[derive(Subcommand, Debug)]
pub enum OlogInstanceQuery {
    /// List concrete entities realizing one abstract entity.
    #[command(
        after_help = "EXAMPLES:\n  neume olog query realizes --result realization.json --source entity1:phrase"
    )]
    Realizes(OlogRealizesArgs),
    /// Show the transform trace that introduced one concrete entity.
    #[command(
        name = "introduced-by",
        after_help = "EXAMPLES:\n  neume olog query introduced-by --result realization.json --entity entity1:note"
    )]
    IntroducedBy(OlogIntroducedByArgs),
    /// List regions carrying more than one distinct analysis.
    #[command(
        name = "competing-analyses",
        after_help = "EXAMPLES:\n  neume olog query competing-analyses roman.json set-class.json"
    )]
    CompetingAnalyses(OlogCompetingAnalysesArgs),
    /// Explain a selected one-to-many realization.
    #[command(
        after_help = "EXAMPLES:\n  neume olog query doubling --request request.json --result realization.json --source entity1:phrase"
    )]
    Doubling(OlogDoublingArgs),
    /// List packages attributed to one structural operation.
    #[command(
        after_help = "EXAMPLES:\n  neume olog query package --result realization.json --operation transpose"
    )]
    Package(OlogPackageArgs),
}

/// Arguments for the member-to-concrete query.
#[derive(Args, Debug)]
pub struct OlogRealizesArgs {
    /// Canonical realization-result JSON.
    #[arg(long)]
    pub result: PathBuf,
    /// Abstract source entity.
    #[arg(long)]
    pub source: EntityId,
}

/// Arguments for the concrete-to-transform query.
#[derive(Args, Debug)]
pub struct OlogIntroducedByArgs {
    /// Canonical realization-result JSON.
    #[arg(long)]
    pub result: PathBuf,
    /// Concrete entity.
    #[arg(long)]
    pub entity: EntityId,
}

/// Arguments for the competing-analysis query.
#[derive(Args, Debug)]
pub struct OlogCompetingAnalysesArgs {
    /// Canonical analysis-overlay JSON files.
    #[arg(required = true)]
    pub overlays: Vec<PathBuf>,
}

/// Arguments for the doubling-evidence query.
#[derive(Args, Debug)]
pub struct OlogDoublingArgs {
    /// Canonical realization-request JSON.
    #[arg(long)]
    pub request: PathBuf,
    /// Canonical realization-result JSON.
    #[arg(long)]
    pub result: PathBuf,
    /// Abstract source entity realized more than once.
    #[arg(long)]
    pub source: EntityId,
}

/// Arguments for the operation-to-package query.
#[derive(Args, Debug)]
pub struct OlogPackageArgs {
    /// Canonical realization-result JSON.
    #[arg(long)]
    pub result: PathBuf,
    /// Stable structural operation name.
    #[arg(long)]
    pub operation: String,
}

/// Dispatch `neume olog`.
pub fn run(args: &OlogArgs) -> Result<(), CliError> {
    match &args.action {
        OlogAction::Dot(a) => {
            let mut olog = build_workspace_olog(a.theories, a.architecture)?;
            if let Some(root) = &a.root {
                olog = olog
                    .rooted_at(root)
                    .map_err(|e| CliError::Output(format!("rooted_at: {e}")))?;
            }
            print!("{}", to_dot(&olog));
            Ok(())
        }
        OlogAction::Concepts(scope) => {
            let olog = build_workspace_olog(scope.theories, scope.architecture)?;
            let mut names: Vec<String> =
                olog.concepts().map(|v| v.id.as_str().to_owned()).collect();
            names.sort();
            for n in names {
                println!("{n}");
            }
            Ok(())
        }
        OlogAction::Path(a) => {
            let olog = build_workspace_olog(a.theories, a.architecture)?;
            if let Some(path) = olog.shortest_directed_path(&a.from, &a.to) {
                for name in path {
                    println!("{}", name.as_str());
                }
            }
            Ok(())
        }
        OlogAction::ArchitecturePath(args) => {
            let olog = architecture_olog()
                .map_err(|error| CliError::Output(format!("architecture olog: {error}")))?;
            if let Some(path) = architecture_query_path(&olog, args.query.into()) {
                for name in path {
                    println!("{}", name.as_str());
                }
            }
            Ok(())
        }
        OlogAction::Query(query) => run_instance_query(query, &mut std::io::stdout().lock()),
    }
}

fn build_workspace_olog(
    include_theories: bool,
    include_architecture: bool,
) -> Result<Olog, CliError> {
    if include_architecture {
        return architecture_olog()
            .map_err(|error| CliError::Output(format!("architecture olog: {error}")));
    }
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

fn run_instance_query(
    query: &OlogInstanceQuery,
    out: &mut impl std::io::Write,
) -> Result<(), CliError> {
    match query {
        OlogInstanceQuery::Realizes(args) => {
            let result: RealizationResult = read_json(&args.result)?;
            for target in realizing_entities(&result, args.source) {
                writeln!(out, "{target}")?;
            }
        }
        OlogInstanceQuery::IntroducedBy(args) => {
            let result: RealizationResult = read_json(&args.result)?;
            if let Some(trace) = introducing_transform(&result, args.entity) {
                writeln!(
                    out,
                    "step={} package={}@{} inputs={:?} outputs={:?}",
                    trace.id(),
                    trace.package().key(),
                    trace.package().version(),
                    trace.input_entities(),
                    trace.output_entities()
                )?;
            }
        }
        OlogInstanceQuery::CompetingAnalyses(args) => {
            let overlays = args
                .overlays
                .iter()
                .map(|path| read_json(path))
                .collect::<Result<Vec<AnalysisOverlay>, _>>()?;
            for competing in competing_analysis_regions(&overlays) {
                writeln!(out, "region {}", competing.region_id())?;
                for analysis in competing.analyses() {
                    writeln!(
                        out,
                        "  analysis={} kind={} package={}@{}",
                        analysis.id(),
                        analysis.kind().as_str(),
                        analysis.provenance().package().key(),
                        analysis.provenance().package().version()
                    )?;
                }
            }
        }
        OlogInstanceQuery::Doubling(args) => {
            let request: RealizationRequest = read_json(&args.request)?;
            let result: RealizationResult = read_json(&args.result)?;
            if let Some(explanation) = explain_doubling(&request, &result, args.source)
                .map_err(|error| CliError::Usage(error.to_string()))?
            {
                writeln!(
                    out,
                    "source={} targets={:?}",
                    explanation.source(),
                    explanation.targets()
                )?;
                for constraint in explanation.policy().hard_constraints() {
                    writeln!(out, "hard {}", constraint.kind().as_str())?;
                }
                for term in explanation.policy().soft_terms() {
                    writeln!(
                        out,
                        "soft {} weight={}/{}",
                        term.kind().as_str(),
                        term.weight().numerator(),
                        term.weight().denominator()
                    )?;
                }
                writeln!(
                    out,
                    "provenance package={}@{} operation={}",
                    explanation.provenance().package().key(),
                    explanation.provenance().package().version(),
                    explanation.provenance().operation().as_str()
                )?;
                for derivation in explanation.derivations() {
                    writeln!(
                        out,
                        "derivation={} transform-step={}",
                        derivation.id(),
                        derivation.trace().id()
                    )?;
                }
            }
        }
        OlogInstanceQuery::Package(args) => {
            let result: RealizationResult = read_json(&args.result)?;
            for package in operation_packages(&result, &args.operation) {
                writeln!(out, "{}@{}", package.key(), package.version())?;
            }
        }
    }
    Ok(())
}
