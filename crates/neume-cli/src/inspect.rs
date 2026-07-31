//! `neume inspect`: structure- and tradition-agnostic artifact inspection.
//!
//! Every view consumes a canonical library carrier rather than guessing at
//! musical meaning from MIDI notes or package-specific strings. Persisted
//! transform explanations are delegated to [`neume_transform`], keeping one
//! source of truth for concise and expanded derivations.

use std::fmt::Write as _;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use clap::{Args, Subcommand, ValueEnum};
use neume_realize::{
    ExactCost, ExactQuantity, GeneratedCandidate, NamedCost, RealizationInspection,
    RealizationResult, RealizationResultInspectionProjection, RealizationSearchResult,
    StructuralProvenance, project_derivation,
};
use neume_structure::{
    Analysis, AnalysisInspectionProjection, EntityId, ExtensionPayload, MusicalDiagram,
};
use neume_transform::{TransformExplanationDetail, TransformExplanationError, TransformTraceIndex};
use serde::de::DeserializeOwned;

use crate::CliError;

/// Arguments for structural artifact inspection.
#[derive(Args, Debug)]
pub struct InspectArgs {
    /// Explanation density for every view.
    #[arg(long, value_enum, default_value_t = InspectDetail::Concise, global = true)]
    pub detail: InspectDetail,
    /// Structural view and its canonical artifact.
    #[command(subcommand)]
    pub action: InspectAction,
}

/// Human-readable inspection density.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum InspectDetail {
    /// Stable identities and the principal structural decisions.
    #[default]
    Concise,
    /// Include open payloads, relations, requirements, and complete evidence.
    Expanded,
}

impl From<InspectDetail> for TransformExplanationDetail {
    fn from(value: InspectDetail) -> Self {
        match value {
            InspectDetail::Concise => Self::Concise,
            InspectDetail::Expanded => Self::Expanded,
        }
    }
}

/// Canonical carrier views supported by `neume inspect`.
#[derive(Subcommand, Debug)]
pub enum InspectAction {
    /// Inspect an abstract or concrete finite musical diagram.
    #[command(after_help = "EXAMPLES:\n  neume inspect abstract diagram.json")]
    Abstract(InspectFileArgs),
    /// Inspect one context-bound analysis.
    #[command(after_help = "EXAMPLES:\n  neume inspect analysis analysis.json --detail expanded")]
    Analysis(InspectFileArgs),
    /// Inspect one generated realization candidate.
    #[command(after_help = "EXAMPLES:\n  neume inspect candidate candidate.json")]
    Candidate(InspectFileArgs),
    /// Inspect the globally selected realization path.
    #[command(
        name = "selected-path",
        after_help = "EXAMPLES:\n  neume inspect selected-path search.json --detail expanded"
    )]
    SelectedPath(InspectFileArgs),
    /// Inspect exact local and global realization costs.
    #[command(after_help = "EXAMPLES:\n  neume inspect cost search.json --detail expanded")]
    Cost(InspectFileArgs),
    /// Inspect result provenance, optionally explaining one concrete entity.
    #[command(
        after_help = "EXAMPLES:\n  neume inspect provenance result.json\n  neume inspect provenance result.json --entity entity1:..."
    )]
    Provenance(InspectProvenanceArgs),
    /// Inspect one complete cross-package audition session.
    #[command(
        after_help = "EXAMPLES:\n  neume inspect audition realization-inspection.json --detail expanded"
    )]
    Audition(InspectFileArgs),
    /// Realize a Neume source file and inspect its retained selected result.
    #[command(
        name = "source-provenance",
        after_help = "EXAMPLES:\n  neume inspect source-provenance song.neu\n  neume inspect source-provenance song.neu --binding harmony --position 2"
    )]
    SourceProvenance(InspectSourceProvenanceArgs),
}

/// One canonical JSON artifact, or `-` for standard input.
#[derive(Args, Debug)]
pub struct InspectFileArgs {
    /// Canonical JSON artifact path, or `-` for standard input.
    pub file: PathBuf,
}

/// Provenance lookup arguments.
#[derive(Args, Debug)]
pub struct InspectProvenanceArgs {
    /// Canonical realization-result JSON path, or `-` for standard input.
    pub file: PathBuf,
    /// Explain only this concrete entity.
    #[arg(long)]
    pub entity: Option<EntityId>,
}

/// Provenance lookup against a package-aware scheduled source file.
#[derive(Args, Debug)]
pub struct InspectSourceProvenanceArgs {
    /// Neume source file to elaborate, realize, and schedule.
    pub file: PathBuf,
    /// Structural binding to inspect. Required when several are materialized.
    #[arg(long)]
    pub binding: Option<String>,
    /// Zero-based realization position within the selected binding.
    #[arg(long, default_value_t = 0)]
    pub position: usize,
    /// Explain only this concrete entity.
    #[arg(long)]
    pub entity: Option<EntityId>,
}

/// Inspect a canonical artifact and write the human-readable view to stdout.
pub fn run(args: &InspectArgs) -> Result<(), CliError> {
    let stdout = std::io::stdout();
    let mut lock = stdout.lock();
    run_into(args, &mut lock)
}

/// Inspect a canonical artifact into a caller-selected output sink.
pub fn run_into<W: std::io::Write>(args: &InspectArgs, out: &mut W) -> Result<(), CliError> {
    let rendered = match &args.action {
        InspectAction::Abstract(file) => {
            render_diagram(&read_json(&file.file)?, args.detail, "abstract")
        }
        InspectAction::Analysis(file) => render_analysis(&read_json(&file.file)?, args.detail),
        InspectAction::Candidate(file) => render_candidate(&read_json(&file.file)?, args.detail),
        InspectAction::SelectedPath(file) => {
            render_selected_path(&read_json(&file.file)?, args.detail)
        }
        InspectAction::Cost(file) => render_costs(&read_json(&file.file)?, args.detail),
        InspectAction::Provenance(provenance) => render_provenance(
            &read_json(&provenance.file)?,
            provenance.entity,
            args.detail,
        )
        .map_err(|error| CliError::Usage(error.to_string()))?,
        InspectAction::Audition(file) => {
            render_realization_inspection(&read_json(&file.file)?, args.detail)
        }
        InspectAction::SourceProvenance(provenance) => {
            render_source_provenance(provenance, args.detail)?
        }
    };
    write!(out, "{rendered}")?;
    Ok(())
}

/// Render ranked auditions, rejections, edits, freeze state, and provenance.
#[must_use]
pub fn render_realization_inspection(
    inspection: &RealizationInspection,
    detail: InspectDetail,
) -> String {
    let mut out = String::new();
    let frozen_revision = inspection.frozen_revision();
    let _ = writeln!(
        out,
        "audition positions={} frozen-prefix={} manual-anchors={} plans={}",
        inspection.requests().len(),
        frozen_revision.frozen_prefix(),
        inspection.manual_anchors().len(),
        inspection.plans().len()
    );
    for (position, result) in inspection.finalized().iter().enumerate() {
        let projected = RealizationResultInspectionProjection::from(result);
        let plan = inspection
            .plans()
            .iter()
            .find(|binding| binding.position() == position)
            .expect("validated inspection has one plan per position");
        let _ = writeln!(
            out,
            "selected position={} result={} diagram={} plan={} cost={}",
            position,
            projected.id,
            projected.diagram_id,
            plan.plan_id(),
            exact_fraction(projected.cost)
        );
        render_structural_provenance(&mut out, result.provenance(), "selected");
        for ranked in inspection
            .ranked_candidates()
            .iter()
            .filter(|candidate| candidate.position() == position)
        {
            let _ = writeln!(
                out,
                "candidate position={} rank={} diagram={} generator={} local-cost={}",
                position,
                ranked.rank(),
                ranked.candidate().concrete().id(),
                ranked.candidate().generator().as_str(),
                exact_cost(ranked.local_total())
            );
            if detail == InspectDetail::Expanded {
                for cost in ranked.local_costs() {
                    render_named_cost(&mut out, "  candidate-cost", cost);
                }
            }
        }
    }
    for anchor in inspection.manual_anchors() {
        let _ = writeln!(
            out,
            "manual-anchor position={} abstract={} concrete={}",
            anchor.position(),
            anchor.constraint().abstract_entity(),
            anchor.constraint().concrete_entity()
        );
        if detail == InspectDetail::Expanded {
            render_structural_provenance(&mut out, anchor.provenance(), "  anchor");
        }
    }
    for rejected in inspection.rejected_candidates() {
        let _ = writeln!(
            out,
            "rejected request={} candidate={}",
            rejected.request_id(),
            payload(rejected.candidate())
        );
        for violation in rejected.violations() {
            let _ = writeln!(
                out,
                "  violation={} entities={:?}{}",
                violation.constraint().as_str(),
                violation.entities(),
                if detail == InspectDetail::Expanded {
                    format!(" evidence={}", payload(violation.evidence()))
                } else {
                    String::new()
                }
            );
        }
    }
    out
}

fn render_source_provenance(
    args: &InspectSourceProvenanceArgs,
    detail: InspectDetail,
) -> Result<String, CliError> {
    let loaded = crate::source::load_program(&args.file)?;
    let schedule = crate::source::render_schedule(&loaded.program, &loaded.source, &loaded.path)?;
    let (binding, materialization) = match &args.binding {
        Some(binding) => schedule
            .materializations
            .get_key_value(binding)
            .ok_or_else(|| {
                CliError::Usage(format!(
                    "structural binding `{binding}` is not materialized; available bindings: {}",
                    schedule
                        .materializations
                        .keys()
                        .map(String::as_str)
                        .collect::<Vec<_>>()
                        .join(", ")
                ))
            })?,
        None if schedule.materializations.len() == 1 => schedule
            .materializations
            .first_key_value()
            .expect("one materialization has a first entry"),
        None => {
            return Err(CliError::Usage(format!(
                "source has {} materialized structural bindings; pass --binding with one of: {}",
                schedule.materializations.len(),
                schedule
                    .materializations
                    .keys()
                    .map(String::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            )));
        }
    };
    let segment = materialization
        .segments()
        .get(args.position)
        .ok_or_else(|| {
            CliError::Usage(format!(
                "binding `{binding}` has {} realization positions; position {} is out of range",
                materialization.segments().len(),
                args.position
            ))
        })?;
    render_provenance(segment.plan().realization(), args.entity, detail)
        .map_err(|error| CliError::Usage(error.to_string()))
}

pub(crate) fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T, CliError> {
    let mut source = String::new();
    if path == Path::new("-") {
        std::io::stdin().read_to_string(&mut source)?;
    } else {
        source = std::fs::read_to_string(path)?;
    }
    Ok(serde_json::from_str(&source)?)
}

/// Render a finite musical diagram without assigning package-specific meaning.
#[must_use]
pub fn render_diagram(diagram: &MusicalDiagram, detail: InspectDetail, label: &str) -> String {
    let mut out = String::new();
    let scope = diagram.scope();
    let _ = writeln!(out, "{label} diagram {}", diagram.id());
    let _ = writeln!(
        out,
        "scope theory={} model={} context={}",
        scope.theory_id(),
        scope.model_id(),
        scope.context_id()
    );
    let _ = writeln!(
        out,
        "entities={} relations={}",
        diagram.entities().len(),
        diagram.relations().len()
    );
    for entity in diagram.entities() {
        let _ = writeln!(
            out,
            "entity {} key={} kind={}",
            entity.id(),
            entity.key().as_str(),
            entity.kind().as_str()
        );
        if detail == InspectDetail::Expanded {
            let _ = writeln!(out, "  payload {}", payload(entity.payload()));
        }
    }
    if detail == InspectDetail::Expanded {
        for relation in diagram.relations() {
            let _ = writeln!(
                out,
                "relation {} key={} kind={}",
                relation.id(),
                relation.key().as_str(),
                relation.kind().as_str()
            );
            for endpoint in relation.endpoints() {
                let _ = writeln!(
                    out,
                    "  endpoint role={} entity={}",
                    endpoint.role().as_str(),
                    endpoint.entity_id()
                );
            }
            let _ = writeln!(out, "  payload {}", payload(relation.payload()));
        }
    }
    out
}

/// Render one context-bound analysis and its source/package provenance.
#[must_use]
pub fn render_analysis(analysis: &Analysis, detail: InspectDetail) -> String {
    let mut out = String::new();
    let projected = AnalysisInspectionProjection::from(analysis);
    let scope = analysis.scope();
    let _ = writeln!(out, "analysis {}", projected.id);
    let _ = writeln!(
        out,
        "scope theory={} model={} context={}",
        scope.theory_id(),
        scope.model_id(),
        scope.context_id()
    );
    let _ = writeln!(
        out,
        "subject diagram={} region={}",
        analysis.diagram_id(),
        projected.region_id
    );
    let _ = writeln!(
        out,
        "frame={} kind={} status={:?} authority={:?}",
        projected.frame,
        projected.kind,
        projected.status,
        analysis.authority()
    );
    if let Some((numerator, denominator)) = projected.confidence {
        let _ = writeln!(out, "confidence={numerator}/{denominator}");
    }
    let provenance = analysis.provenance();
    let _ = writeln!(
        out,
        "provenance method={} package={} sources={}",
        projected.method,
        projected.package,
        provenance.sources().len()
    );
    if detail == InspectDetail::Expanded {
        let _ = writeln!(out, "payload {}", payload(analysis.payload()));
        let _ = writeln!(
            out,
            "provenance parameters {}",
            payload(provenance.parameters())
        );
        for source in provenance.sources() {
            let _ = writeln!(
                out,
                "source {}{}",
                source.reference().as_str(),
                source.span().map_or_else(String::new, |span| format!(
                    " bytes {}..{}",
                    span.byte_start, span.byte_end
                ))
            );
        }
    }
    out
}

/// Render one generated candidate and its structural correspondence.
#[must_use]
pub fn render_candidate(candidate: &GeneratedCandidate, detail: InspectDetail) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "candidate generator={}",
        candidate.generator().as_str()
    );
    out.push_str(&render_diagram(candidate.concrete(), detail, "concrete"));
    let correspondence = candidate.correspondence();
    let _ = writeln!(
        out,
        "correspondence {} source={} target={} branches={}",
        correspondence.id(),
        correspondence.source_diagram_id(),
        correspondence.target_diagram_id(),
        correspondence.branches().len()
    );
    let _ = writeln!(
        out,
        "assignments={} demands={} cardinality-events={}",
        candidate.assignments().len(),
        candidate.instrument_demands().len(),
        candidate.cardinality_events().len()
    );
    if detail == InspectDetail::Expanded {
        for branch in correspondence.branches() {
            let _ = writeln!(
                out,
                "branch {} -> {} evidence={}",
                branch.source(),
                branch.target(),
                payload(branch.evidence())
            );
        }
        for assignment in candidate.assignments() {
            let _ = writeln!(
                out,
                "assignment entity={} role={} value={}",
                assignment.entity_id(),
                assignment.role().as_str(),
                payload(assignment.value())
            );
        }
        for demand in candidate.instrument_demands() {
            let _ = writeln!(
                out,
                "demand profile={} entities={:?} value={:?}",
                demand.profile().as_str(),
                demand.entities(),
                demand.demand()
            );
        }
        for event in candidate.cardinality_events() {
            let _ = writeln!(
                out,
                "cardinality {:?} sources={:?} targets={:?}",
                event.operation(),
                event.sources(),
                event.targets()
            );
        }
        let _ = writeln!(out, "description {}", payload(candidate.description()));
        render_structural_provenance(&mut out, correspondence.provenance(), "correspondence");
    }
    out
}

/// Render the globally selected path and every registered candidate decision.
#[must_use]
pub fn render_selected_path(result: &RealizationSearchResult, detail: InspectDetail) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "selected path positions={} transitions={} total-cost={}",
        result.selected().len(),
        result.transitions().len(),
        exact_cost(result.total_cost())
    );
    for (position, selected) in result.selected().iter().enumerate() {
        if let Some(derivation) = result.derivation().get(position) {
            let _ = writeln!(
                out,
                "position {} request={} generator={} candidate={} diagram={} correspondence={}",
                derivation.position(),
                derivation.request_id(),
                derivation.generator().as_str(),
                selected.id(),
                derivation.concrete_diagram_id(),
                derivation.abstract_correspondence_id()
            );
            if let Some(incoming) = derivation.incoming_correspondence_id() {
                let _ = writeln!(out, "  incoming={incoming}");
            }
        } else {
            let _ = writeln!(
                out,
                "position {position} request={} generator={} candidate={} missing-derivation",
                selected.request_id(),
                selected.candidate().generator().as_str(),
                selected.id()
            );
        }
        if detail == InspectDetail::Expanded {
            for cost in selected.local_costs() {
                render_named_cost(&mut out, "  local-cost", cost);
            }
            let _ = writeln!(
                out,
                "  entities={} assignments={}",
                selected.candidate().concrete().entities().len(),
                selected.candidate().assignments().len()
            );
        }
    }
    if detail == InspectDetail::Expanded {
        for (index, transition) in result.transitions().iter().enumerate() {
            let _ = writeln!(
                out,
                "transition {} correspondence={} cardinality-events={}",
                index,
                transition.correspondence().id(),
                transition.cardinality_events().len()
            );
        }
    }
    out
}

/// Render exact path, local, rejection, and tie-break costs.
#[must_use]
pub fn render_costs(result: &RealizationSearchResult, detail: InspectDetail) -> String {
    let mut out = String::new();
    let summary = result.summary();
    let _ = writeln!(out, "total cost {}", exact_cost(result.total_cost()));
    let _ = writeln!(
        out,
        "search generated={} feasible={} rejected={} transitions={} cache-hits={} dominated={}",
        summary.generated_candidates,
        summary.feasible_candidates,
        summary.rejected_candidates,
        summary.evaluated_transitions,
        summary.transition_cost_cache_hits,
        summary.dominated_paths
    );
    for cost in result.named_costs() {
        render_named_cost(&mut out, "global-cost", cost);
    }
    for (position, selected) in result.selected().iter().enumerate() {
        for cost in selected.local_costs() {
            render_named_cost(&mut out, &format!("local-cost position={position}"), cost);
        }
    }
    let _ = writeln!(
        out,
        "hard-rejections={} tie-breaks={}",
        result.rejected_candidates().len(),
        result.tie_break_diagnostics().len()
    );
    if detail == InspectDetail::Expanded {
        for rejected in result.rejected_candidates() {
            let _ = writeln!(
                out,
                "rejected request={} candidate={}",
                rejected.request_id(),
                payload(rejected.candidate())
            );
            for violation in rejected.violations() {
                let _ = writeln!(
                    out,
                    "  violation={} entities={:?} evidence={}",
                    violation.constraint().as_str(),
                    violation.entities(),
                    payload(violation.evidence())
                );
            }
        }
        for diagnostic in result.tie_break_diagnostics() {
            let _ = writeln!(
                out,
                "tie-break rule={} candidate={} outcome={}",
                diagnostic.rule().as_str(),
                payload(diagnostic.compared_candidate()),
                payload(diagnostic.outcome())
            );
        }
    }
    out
}

/// Render complete result provenance or explain one concrete entity.
pub fn render_provenance(
    result: &RealizationResult,
    entity: Option<EntityId>,
    detail: InspectDetail,
) -> Result<String, TransformExplanationError> {
    let mut out = String::new();
    let projected = RealizationResultInspectionProjection::from(result);
    let _ = writeln!(
        out,
        "realization {} request={} context={} concrete={} cost={}",
        projected.id,
        projected.request_id,
        result.context_id(),
        projected.diagram_id,
        exact_fraction(projected.cost)
    );
    render_structural_provenance(&mut out, result.provenance(), "result");
    let transform_traces = result
        .derivation()
        .iter()
        .map(|derivation| derivation.trace().clone())
        .collect::<Vec<_>>();
    let index = TransformTraceIndex::new(&transform_traces)?;
    if let Some(entity_id) = entity {
        let concrete_trace = result
            .traces()
            .iter()
            .find(|trace| trace.concrete_entity_id() == entity_id)
            .ok_or(TransformExplanationError::UnknownOutputEntity { entity_id })?;
        render_entity_origin(&mut out, result, concrete_trace, detail);
        render_transform_explanation(&mut out, &index.explain_entity(entity_id, detail.into())?);
    } else {
        let derivation = project_derivation(result);
        let _ = writeln!(
            out,
            "derivation-nodes={} concrete-origins={} assignments={}",
            derivation.len(),
            result.traces().len(),
            result.assignments().len()
        );
        for trace in result.traces() {
            render_entity_origin(&mut out, result, trace, detail);
            if detail == InspectDetail::Expanded {
                render_transform_explanation(
                    &mut out,
                    &index.explain_entity(trace.concrete_entity_id(), detail.into())?,
                );
            }
        }
    }
    Ok(out)
}

fn render_entity_origin(
    out: &mut String,
    result: &RealizationResult,
    trace: &neume_realize::ConcreteEntityTrace,
    detail: InspectDetail,
) {
    let entity_id = trace.concrete_entity_id();
    let _ = writeln!(out, "entity {entity_id}");
    if let Some(entity) = result.concrete().entity(entity_id) {
        let _ = writeln!(
            out,
            "  structure key={} kind={} payload={}",
            entity.key().as_str(),
            entity.kind().as_str(),
            payload(entity.payload())
        );
    }
    if trace.abstract_sources().is_empty() {
        let _ = writeln!(out, "  abstract-sources=none (structurally derived)");
    } else {
        let _ = writeln!(out, "  abstract-sources={:?}", trace.abstract_sources());
    }
    let _ = writeln!(
        out,
        "  correspondence={} derivation={} transform-step={}",
        trace.correspondence_id(),
        trace.derivation_node_id(),
        trace.transform_step_id()
    );
    for source in trace.abstract_sources() {
        let targets = result
            .correspondence()
            .branches()
            .iter()
            .filter(|branch| branch.source() == *source)
            .map(neume_realize::CorrespondenceBranch::target)
            .collect::<Vec<_>>();
        if targets.len() > 1 {
            let _ = writeln!(out, "  one-to-many source={source} targets={targets:?}");
        }
    }
    for assignment in result
        .assignments()
        .iter()
        .filter(|assignment| assignment.entity_id() == entity_id)
    {
        let _ = writeln!(
            out,
            "  assignment role={} value={}",
            assignment.role().as_str(),
            payload(assignment.value())
        );
    }
    if detail == InspectDetail::Expanded
        && let Some(derivation) = result
            .derivation()
            .iter()
            .find(|derivation| derivation.id() == trace.derivation_node_id())
    {
        let _ = writeln!(
            out,
            "  derivation decisions={}",
            payload(derivation.decisions())
        );
        let _ = writeln!(
            out,
            "  transform evidence={}",
            payload(derivation.trace().evidence())
        );
        render_structural_provenance(out, derivation.provenance(), "  derivation");
    }
}

fn render_transform_explanation(
    out: &mut String,
    explanation: &neume_transform::EntityTransformExplanation,
) {
    for step in &explanation.steps {
        let _ = writeln!(out, "  why {}", step.summary);
        for line in &step.lines {
            let _ = writeln!(out, "    {line}");
        }
    }
}

fn render_named_cost(out: &mut String, label: &str, cost: &NamedCost) {
    let _ = writeln!(
        out,
        "{label} policy={} raw={} weight={} weighted={}",
        cost.policy().as_str(),
        exact_cost(cost.unweighted()),
        exact_quantity(cost.weight()),
        exact_cost(cost.weighted())
    );
}

fn exact_cost(cost: ExactCost) -> String {
    exact_quantity(cost.quantity())
}

fn exact_quantity(quantity: ExactQuantity) -> String {
    format!("{}/{}", quantity.numerator(), quantity.denominator())
}

fn exact_fraction((numerator, denominator): (u64, u64)) -> String {
    format!("{numerator}/{denominator}")
}

fn render_structural_provenance(out: &mut String, provenance: &StructuralProvenance, label: &str) {
    let _ = writeln!(
        out,
        "{label} provenance package={}@{} operation={} details={}",
        provenance.package().key(),
        provenance.package().version(),
        provenance.operation().as_str(),
        payload(provenance.details())
    );
    for source in provenance.sources() {
        let _ = writeln!(
            out,
            "{label} source {}{}",
            source.reference().as_str(),
            source.span().map_or_else(String::new, |span| format!(
                " bytes {}..{}",
                span.byte_start, span.byte_end
            ))
        );
    }
}

fn payload(payload: &ExtensionPayload) -> String {
    serde_json::to_string(payload).unwrap_or_else(|_| "<invalid payload>".to_owned())
}
