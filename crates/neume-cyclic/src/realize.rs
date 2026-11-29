//! Global role-aware realization and the concrete MIDI adapter.

use neume_core::{MidiEvent, Pattern, Ticks};
use neume_pattern_transform::{
    LevelMode, PatternTransformError, density_level, derive_roles, realize_punctuation,
};
use neume_realize::{
    AssignmentRole, CandidateGenerator, CandidateGeneratorName, CandidateGeneratorRegistry,
    CandidateInstrumentDemand, CardinalityEvent, CardinalityOperation, CorrespondenceBranch,
    CorrespondenceRecord, EntityAssignment, GeneratedCandidate, GeneratedLayer,
    HardConstraintRegistry, RealizationEngine, RealizationError, RealizationPolicy,
    RealizationRequest, RealizationRequestSpec, RealizationResult, SoftPolicyRegistry,
    StructuralOperation, StructuralProvenance,
};
use neume_structure::{
    Analysis, AnalysisAuthority, AnalysisFrameRef, AnalysisKind, AnalysisMethod, AnalysisOverlay,
    AnalysisProvenance, AnalysisSpec, AnalysisStatus, CapabilityName, CycleContext,
    DeterministicSeedPath, EnsembleCapabilities, Entity, EntityId, EntityKey, EntityKind,
    ExtensionField, ExtensionKey, ExtensionPayload, ExtensionText, ExtensionValue,
    FieldRequirement, FiniteInterval, InstrumentCapabilities, InstrumentDemand,
    ModelContextRequirements, ModelRef, MusicalContext, MusicalDiagram, MusicalRegion,
    OutputCapability, PackageRef, ProvenanceSource, RealizationKind, RegionSupport,
    SourceReference, TemporalContext, TemporalMode, TheoryRef,
};
use neume_transform::{
    TransformClass, TransformName, TransformSignature, TransformSort, TransformSortName,
    TransformSortRef, TransformTerm,
};

use crate::{CYCLIC_PACKAGE_ID, CyclicEnsemblePlan, CyclicModelError};
use neume_pattern_transform::StructuralTransition;

const THEORY: &str = "neume.cyclic.theory";
const MODEL: &str = "neume.cyclic.model.complementary_ensemble";
const GENERATOR: &str = "neume.cyclic.generator.global_ensemble";
/// Instrument-profile name used by the package's MIDI adapter.
pub const ENSEMBLE_PROFILE: &str = "neume.cyclic.profile.ensemble";

/// Fully selected structural result and its cycle-aware concrete rendering.
#[derive(Clone, Debug, PartialEq)]
pub struct CyclicRealization {
    context: MusicalContext,
    request: RealizationRequest,
    structural: RealizationResult,
    role_patterns: Vec<(String, Pattern<MidiEvent>)>,
    punctuation: Pattern<MidiEvent>,
    combined: Pattern<MidiEvent>,
}

impl CyclicRealization {
    /// Validated musical interpretation context.
    #[must_use]
    pub const fn context(&self) -> &MusicalContext {
        &self.context
    }

    /// Immutable realization request.
    #[must_use]
    pub const fn request(&self) -> &RealizationRequest {
        &self.request
    }

    /// Globally selected structural result with correspondence evidence.
    #[must_use]
    pub const fn structural(&self) -> &RealizationResult {
        &self.structural
    }

    /// Complementary output patterns in operadic leaf order.
    #[must_use]
    pub fn role_patterns(&self) -> &[(String, Pattern<MidiEvent>)] {
        &self.role_patterns
    }

    /// Repeated boundary/punctuation pattern.
    #[must_use]
    pub const fn punctuation(&self) -> &Pattern<MidiEvent> {
        &self.punctuation
    }

    /// All complementary and punctuation layers combined.
    #[must_use]
    pub const fn combined(&self) -> &Pattern<MidiEvent> {
        &self.combined
    }
}

/// Construct the package's explicit theory/model/cycle context.
pub fn cyclic_context(
    plan: &CyclicEnsemblePlan,
    seed: u64,
) -> Result<MusicalContext, CyclicRealizationError> {
    let parts = u32::try_from(plan.roles().len() + plan.boundary().len())
        .map_err(|_| CyclicRealizationError::PartCountOverflow)?;
    cyclic_context_with_capacity(plan, seed, parts)
}

/// Construct an explicit context with a caller-supplied ensemble-part limit.
///
/// This is useful when validating a real backend before rendering. A limit
/// below the plan's global role count is rejected by the standard realization
/// capability boundary.
pub fn cyclic_context_with_capacity(
    plan: &CyclicEnsemblePlan,
    seed: u64,
    maximum_parts: u32,
) -> Result<MusicalContext, CyclicRealizationError> {
    cyclic_context_for_package(
        plan,
        seed,
        maximum_parts,
        CYCLIC_PACKAGE_ID,
        std::iter::empty::<&str>(),
    )
}

/// Construct a cycle context for one package-authored structural transition.
///
/// The selected package and required leadership capability come from typed
/// transition provenance rather than a package-name branch in scheduling.
pub fn cyclic_transition_context(
    plan: &CyclicEnsemblePlan,
    transition: &StructuralTransition,
    seed: u64,
) -> Result<MusicalContext, CyclicRealizationError> {
    let parts = u32::try_from(plan.roles().len() + plan.boundary().len())
        .map_err(|_| CyclicRealizationError::PartCountOverflow)?;
    cyclic_context_for_package(
        plan,
        seed,
        parts,
        &transition.provenance.package_id,
        [transition.leadership.required_capability.as_str()],
    )
}

fn cyclic_context_for_package<'a>(
    plan: &CyclicEnsemblePlan,
    seed: u64,
    maximum_parts: u32,
    package_id: &str,
    capabilities: impl IntoIterator<Item = &'a str>,
) -> Result<MusicalContext, CyclicRealizationError> {
    let theory = TheoryRef::new(THEORY, "1")?;
    let requirements = ModelContextRequirements::new()
        .with_selected_package(FieldRequirement::Required)
        .with_temporal_modes([TemporalMode::Cycle]);
    let model = ModelRef::new(&theory, MODEL, "1", requirements)?;
    let cycle = CycleContext::new(plan.cycle().groups().to_vec(), plan.cycle().anchor())?;
    let profile = InstrumentCapabilities::new()
        .with_max_simultaneous_entities(maximum_parts)?
        .with_max_divisi_parts(maximum_parts)?
        .with_output(OutputCapability::DiscreteEvents);
    let mut ensemble = EnsembleCapabilities::new()
        .with_max_simultaneous_entities(maximum_parts)?
        .with_instrument_profile(CapabilityName::new(ENSEMBLE_PROFILE)?, profile)?;
    for capability in capabilities {
        ensemble = ensemble.with_capability(CapabilityName::new(capability)?);
    }
    MusicalContext::builder(
        theory,
        model,
        TemporalContext::Cycle(cycle),
        DeterministicSeedPath::root(seed),
    )
    .with_ensemble(ensemble)
    .with_selected_package(PackageRef::new(package_id, "1.0.0")?)
    .build()
    .map_err(Into::into)
}

/// Select and render a complete cyclic ensemble as one global assignment.
///
/// Abstract composite and boundary entities are split into every concrete
/// role in one candidate. The standard realization engine checks the complete
/// ensemble capability demand before any MIDI events are produced.
pub fn realize(
    plan: &CyclicEnsemblePlan,
    seed: u64,
) -> Result<CyclicRealization, CyclicRealizationError> {
    let context = cyclic_context(plan, seed)?;
    realize_in_context(plan, context)
}

/// Select and render with an already validated cyclic context.
pub fn realize_in_context(
    plan: &CyclicEnsemblePlan,
    context: MusicalContext,
) -> Result<CyclicRealization, CyclicRealizationError> {
    let (request, source_entity, boundary_entity) = request(&context, plan)?;
    let mut generators = CandidateGeneratorRegistry::new();
    generators.register(CyclicCandidateGenerator::new(
        context.clone(),
        plan,
        source_entity,
        boundary_entity,
    )?)?;
    let search = RealizationEngine::new(
        generators,
        HardConstraintRegistry::new(),
        SoftPolicyRegistry::new(),
    )
    .realize(std::slice::from_ref(&request))?;
    let structural = search.finalize(0, &request)?;
    let (role_patterns, punctuation, combined) = render(plan)?;
    Ok(CyclicRealization {
        context,
        request,
        structural,
        role_patterns,
        punctuation,
        combined,
    })
}

struct CyclicCandidateGenerator {
    name: CandidateGeneratorName,
    context: MusicalContext,
    roles: Vec<(String, Vec<u32>)>,
    boundaries: Vec<(String, u32, u8)>,
    source_identity: String,
    cycle_anchor: u32,
    cycle_groups: Vec<u32>,
    pulse_ticks: Ticks,
    density_section_cycles: Vec<u32>,
    density_arc: Vec<String>,
    source_entity: EntityId,
    boundary_entity: EntityId,
    total_cycles: u32,
}

impl CyclicCandidateGenerator {
    fn new(
        context: MusicalContext,
        plan: &CyclicEnsemblePlan,
        source_entity: EntityId,
        boundary_entity: EntityId,
    ) -> Result<Self, CyclicRealizationError> {
        Ok(Self {
            name: CandidateGeneratorName::new(GENERATOR)?,
            context,
            roles: plan
                .roles()
                .iter()
                .map(|role| (role.name().to_owned(), role.phases().to_vec()))
                .collect(),
            boundaries: plan
                .boundary()
                .iter()
                .map(|stroke| (stroke.role().to_owned(), stroke.phase(), stroke.level()))
                .collect(),
            source_identity: plan.source_cycle().name.clone(),
            cycle_anchor: plan.cycle().anchor(),
            cycle_groups: plan.cycle().groups().to_vec(),
            pulse_ticks: plan.cycle().pulse_ticks(),
            density_section_cycles: plan
                .form()
                .ordered_sections()
                .iter()
                .map(|section| section.cycles())
                .collect(),
            density_arc: plan
                .form()
                .ordered_sections()
                .iter()
                .map(|section| {
                    format!(
                        "{}:{}:{}/{}",
                        section.name(),
                        section.density().name(),
                        section.density().numerator(),
                        section.density().denominator()
                    )
                })
                .collect(),
            source_entity,
            boundary_entity,
            total_cycles: plan.form().total_cycles()?,
        })
    }

    fn cycle_evidence(&self) -> [ExtensionField; 5] {
        [
            count_field(
                "cycle_anchor",
                usize::try_from(self.cycle_anchor).expect("u32 anchor fits usize"),
            ),
            sequence_count_field("cycle_groups", &self.cycle_groups),
            ExtensionField::new(
                ExtensionKey::new("pulse_ticks").expect("built-in cyclic key is valid"),
                ExtensionValue::Integer(self.pulse_ticks),
            ),
            sequence_count_field("density_section_cycles", &self.density_section_cycles),
            sequence_text_field("density_arc", &self.density_arc),
        ]
    }
}

impl CandidateGenerator for CyclicCandidateGenerator {
    fn name(&self) -> &CandidateGeneratorName {
        &self.name
    }

    fn maximum_candidates(&self) -> usize {
        1
    }

    fn generate(
        &self,
        request: &RealizationRequest,
        _position: usize,
        _preceding: &[GeneratedCandidate],
    ) -> Result<GeneratedLayer, RealizationError> {
        let mut builder = MusicalDiagram::builder(&self.context);
        let mut role_entities = Vec::with_capacity(self.roles.len());
        let mut boundary_entities = Vec::with_capacity(self.boundaries.len());
        let mut assignments = Vec::with_capacity(self.roles.len() + self.boundaries.len());

        for (index, (role, phases)) in self.roles.iter().enumerate() {
            let entity = Entity::new(
                &self.context,
                EntityKey::new(format!("cyclic.realized.role.{index}"))?,
                EntityKind::new("neume.cyclic.complementary_role")?,
                payload(
                    [
                        count_field("role_index", index),
                        count_field(
                            "total_cycles",
                            usize::try_from(self.total_cycles).expect("u32 cycle count fits usize"),
                        ),
                        text_field("role", role),
                        text_field("source_identity", &self.source_identity),
                        sequence_count_field("owned_phases", phases),
                        count_field(
                            "maximum_parts",
                            usize::try_from(
                                self.context
                                    .ensemble()
                                    .max_simultaneous_entities()
                                    .unwrap_or(0),
                            )
                            .expect("u32 capacity fits usize"),
                        ),
                    ]
                    .into_iter()
                    .chain(self.cycle_evidence()),
                ),
            );
            let id = entity.id();
            builder
                .add_entity(entity)
                .map_err(|error| diagram_error(&error))?;
            role_entities.push(id);
            assignments.push(EntityAssignment::new(
                id,
                AssignmentRole::new("complementary_role")?,
                payload([count_field("role_index", index)]),
            ));
        }
        for (index, (role, phase, level)) in self.boundaries.iter().enumerate() {
            let entity = Entity::new(
                &self.context,
                EntityKey::new(format!("cyclic.realized.boundary.{index}"))?,
                EntityKind::new("neume.cyclic.boundary_role")?,
                payload(
                    [
                        count_field("boundary_index", index),
                        text_field("role", role),
                        text_field("source_identity", &self.source_identity),
                        count_field(
                            "phase",
                            usize::try_from(*phase).expect("u32 phase fits usize"),
                        ),
                        count_field("level", usize::from(*level)),
                        count_field(
                            "maximum_parts",
                            usize::try_from(
                                self.context
                                    .ensemble()
                                    .max_simultaneous_entities()
                                    .unwrap_or(0),
                            )
                            .expect("u32 capacity fits usize"),
                        ),
                    ]
                    .into_iter()
                    .chain(self.cycle_evidence()),
                ),
            );
            let id = entity.id();
            builder
                .add_entity(entity)
                .map_err(|error| diagram_error(&error))?;
            boundary_entities.push(id);
            assignments.push(EntityAssignment::new(
                id,
                AssignmentRole::new("boundary_role")?,
                payload([count_field("boundary_index", index)]),
            ));
        }
        let concrete = builder.build().map_err(|error| diagram_error(&error))?;
        let mut branches = role_entities
            .iter()
            .map(|target| {
                CorrespondenceBranch::new(self.source_entity, *target, ExtensionPayload::new())
            })
            .collect::<Vec<_>>();
        branches.extend(boundary_entities.iter().map(|target| {
            CorrespondenceBranch::new(self.boundary_entity, *target, ExtensionPayload::new())
        }));
        let correspondence = CorrespondenceRecord::new(
            request.abstract_material(),
            &concrete,
            branches,
            provenance("candidate.correspondence")?,
        )?;
        let mut cardinality = vec![split_or_continue(self.source_entity, &role_entities)?];
        cardinality.push(split_or_continue(self.boundary_entity, &boundary_entities)?);
        let all_entities = role_entities
            .iter()
            .chain(&boundary_entities)
            .copied()
            .collect::<Vec<_>>();
        let count = u32::try_from(all_entities.len())
            .map_err(|_| RealizationError::ExactArithmeticOverflow)?;
        let demand = CandidateInstrumentDemand::new(
            all_entities,
            CapabilityName::new(ENSEMBLE_PROFILE)
                .map_err(|error| RealizationError::InvalidDiagnosticPayload(error.to_string()))?,
            InstrumentDemand::new()
                .with_simultaneous_entities(count)
                .with_divisi_parts(count)
                .with_output(OutputCapability::DiscreteEvents),
        )?;
        let candidate = GeneratedCandidate::new(
            request,
            self.name.clone(),
            concrete,
            correspondence,
            assignments,
            vec![demand],
            cardinality,
            payload([
                count_field("roles", self.roles.len()),
                count_field("boundaries", self.boundaries.len()),
                count_field(
                    "total_cycles",
                    usize::try_from(self.total_cycles).expect("u32 fits usize"),
                ),
            ]),
        )?;
        GeneratedLayer::new(vec![candidate], Vec::new())
    }
}

fn split_or_continue(
    source: EntityId,
    targets: &[EntityId],
) -> Result<CardinalityEvent, RealizationError> {
    let operation = if targets.len() == 1 {
        CardinalityOperation::Continuation
    } else {
        CardinalityOperation::Split
    };
    CardinalityEvent::new(operation, [source], targets.to_vec())
}

fn request(
    context: &MusicalContext,
    plan: &CyclicEnsemblePlan,
) -> Result<(RealizationRequest, EntityId, EntityId), CyclicRealizationError> {
    let composite = Entity::new(
        context,
        EntityKey::new("cyclic.abstract.composite")?,
        EntityKind::new("neume.cyclic.composite_source")?,
        payload([count_field("pulses", plan.cycle().pulse_count() as usize)]),
    );
    let source_entity = composite.id();
    let boundary = Entity::new(
        context,
        EntityKey::new("cyclic.abstract.boundary")?,
        EntityKind::new("neume.cyclic.boundary_source")?,
        payload([count_field("anchor", plan.cycle().anchor() as usize)]),
    );
    let boundary_entity = boundary.id();
    let mut builder = MusicalDiagram::builder(context);
    builder
        .add_entity(composite)
        .map_err(|error| diagram_model_error(&error))?;
    builder
        .add_entity(boundary)
        .map_err(|error| diagram_model_error(&error))?;
    let diagram = builder
        .build()
        .map_err(|error| diagram_model_error(&error))?;
    let region = MusicalRegion::new(
        &diagram,
        RegionSupport::Interval(FiniteInterval::new(0, plan.span_ticks()?)?),
        [source_entity, boundary_entity],
        [],
    )?;
    let analysis = Analysis::new(
        context,
        &region,
        AnalysisSpec::new(
            AnalysisFrameRef::new("neume.cyclic.frame", "1")?,
            AnalysisKind::new("neume.cyclic.ensemble_realization")?,
            ExtensionPayload::new(),
            AnalysisProvenance::new(
                AnalysisMethod::new("neume.cyclic.authored")?,
                PackageRef::new(CYCLIC_PACKAGE_ID, "1.0.0")?,
                [],
                ExtensionPayload::new(),
            )?,
            AnalysisAuthority::Authored,
            AnalysisStatus::Prescriptive,
        ),
    )?;
    let analysis_id = analysis.id();
    let mut overlay = AnalysisOverlay::new(&region);
    overlay.add(analysis)?;
    let selected = overlay.select_for_realization(
        analysis_id,
        RealizationKind::new("neume.cyclic.ensemble_target")?,
        ExtensionPayload::new(),
    )?;
    let package = PackageRef::new(CYCLIC_PACKAGE_ID, "1.0.0")?;
    let sort = TransformSort::atom(TransformSortRef::new(
        package,
        context.model(),
        TransformSortName::new("cyclic_ensemble")?,
    ));
    let transform = TransformTerm::primitive(
        TransformSignature::new(sort.clone(), sort, TransformClass::TotalDeterministicPure),
        TransformName::new("neume.cyclic.realize_global_ensemble")?,
        ExtensionPayload::new(),
        None,
    )?;
    let request = RealizationRequest::new(
        selected,
        RealizationRequestSpec::new(
            diagram,
            context.model().clone(),
            context.ensemble().clone(),
            transform,
            RealizationPolicy::new([], [])?,
            DeterministicSeedPath::root(0xC1C1_E001),
            provenance("request")?,
        ),
    )?;
    Ok((request, source_entity, boundary_entity))
}

type RenderedPatterns = (
    Vec<(String, Pattern<MidiEvent>)>,
    Pattern<MidiEvent>,
    Pattern<MidiEvent>,
);

fn render(plan: &CyclicEnsemblePlan) -> Result<RenderedPatterns, CyclicRealizationError> {
    let base_roles = derive_roles(plan.source_cycle(), &plan.role_scheme());
    let mut role_patterns = base_roles
        .iter()
        .map(|(name, _)| (name.clone(), Pattern::empty(name)))
        .collect::<Vec<_>>();
    let mut cursor = 0_i64;
    for section in plan.form().ordered_sections() {
        for (index, (_, base)) in base_roles.iter().enumerate() {
            let role = &plan.roles()[index];
            let section_pattern = density_level(
                base,
                plan.cycle(),
                section.density().numerator(),
                section.density().denominator(),
                LevelMode::FixedCycle,
            )
            .repeat(section.cycles(), plan.cycle().cycle_ticks())
            .shift(cursor)
            .map(|event| {
                event
                    .with_channel(role.channel())
                    .with_velocity(role.scale_velocity(event.velocity()))
            });
            role_patterns[index].1 = role_patterns[index].1.merge(&section_pattern);
        }
        cursor = cursor
            .checked_add(
                plan.cycle()
                    .cycle_ticks()
                    .checked_mul(i64::from(section.cycles()))
                    .ok_or(CyclicModelError::FormOverflow)?,
            )
            .ok_or(CyclicModelError::FormOverflow)?;
    }
    let hits = plan
        .boundary()
        .iter()
        .map(crate::BoundaryStroke::hit)
        .collect::<Vec<_>>();
    let bindings = plan
        .boundary()
        .iter()
        .map(crate::BoundaryStroke::binding)
        .collect::<Vec<_>>();
    let punctuation = realize_punctuation(&hits, &bindings, plan.cycle(), plan.span_ticks()?, 1.0)?;
    let combined = role_patterns
        .iter()
        .fold(punctuation.clone(), |combined, (_, role)| {
            combined.merge(role)
        });
    Ok((role_patterns, punctuation, combined))
}

fn provenance(operation: &str) -> Result<StructuralProvenance, RealizationError> {
    StructuralProvenance::new(
        PackageRef::new(CYCLIC_PACKAGE_ID, "1.0.0")?,
        StructuralOperation::new(format!("neume.cyclic.{operation}"))?,
        [ProvenanceSource::whole(SourceReference::new(
            "neume.cyclic.realization",
        )?)],
        ExtensionPayload::new(),
    )
}

fn payload(fields: impl IntoIterator<Item = ExtensionField>) -> ExtensionPayload {
    ExtensionPayload::from_fields(fields).expect("built-in cyclic payload is valid")
}

fn count_field(name: &str, value: usize) -> ExtensionField {
    ExtensionField::new(
        ExtensionKey::new(name).expect("built-in cyclic key is valid"),
        ExtensionValue::Count(u64::try_from(value).expect("usize count fits u64")),
    )
}

fn text_field(name: &str, value: &str) -> ExtensionField {
    ExtensionField::new(
        ExtensionKey::new(name).expect("built-in cyclic key is valid"),
        ExtensionValue::Text(
            ExtensionText::new(value).expect("checked cyclic names form valid evidence"),
        ),
    )
}

fn sequence_count_field(name: &str, values: &[u32]) -> ExtensionField {
    ExtensionField::new(
        ExtensionKey::new(name).expect("built-in cyclic key is valid"),
        ExtensionValue::Sequence(
            values
                .iter()
                .map(|value| ExtensionValue::Count(u64::from(*value)))
                .collect(),
        ),
    )
}

fn sequence_text_field(name: &str, values: &[String]) -> ExtensionField {
    ExtensionField::new(
        ExtensionKey::new(name).expect("built-in cyclic key is valid"),
        ExtensionValue::Sequence(
            values
                .iter()
                .map(|value| {
                    ExtensionValue::Text(
                        ExtensionText::new(value)
                            .expect("checked cyclic density forms valid evidence"),
                    )
                })
                .collect(),
        ),
    )
}

fn diagram_error(error: &neume_structure::DiagramError) -> RealizationError {
    RealizationError::InvalidDiagnosticPayload(error.to_string())
}

fn diagram_model_error(error: &neume_structure::DiagramError) -> CyclicRealizationError {
    CyclicRealizationError::Structure(error.to_string())
}

/// Cyclic ensemble construction or realization failure.
#[derive(Debug, thiserror::Error)]
pub enum CyclicRealizationError {
    /// Invalid high-level structural plan.
    #[error(transparent)]
    Model(#[from] CyclicModelError),
    /// Context construction failed.
    #[error(transparent)]
    Context(#[from] neume_structure::ContextError),
    /// Diagram, region, or analysis construction failed.
    #[error("invalid cyclic structure: {0}")]
    Structure(String),
    /// Standard realization rejected the request or evidence.
    #[error(transparent)]
    Realization(#[from] RealizationError),
    /// Cycle-local punctuation or density rendering failed.
    #[error(transparent)]
    Pattern(#[from] PatternTransformError),
    /// Role and boundary count cannot fit the canonical count carrier.
    #[error("cyclic ensemble has too many parts")]
    PartCountOverflow,
}

impl From<neume_structure::ReferenceError> for CyclicRealizationError {
    fn from(error: neume_structure::ReferenceError) -> Self {
        Self::Structure(error.to_string())
    }
}

impl From<neume_structure::RegionError> for CyclicRealizationError {
    fn from(error: neume_structure::RegionError) -> Self {
        Self::Structure(error.to_string())
    }
}

impl From<neume_structure::AnalysisError> for CyclicRealizationError {
    fn from(error: neume_structure::AnalysisError) -> Self {
        Self::Structure(error.to_string())
    }
}

impl From<neume_transform::TransformError> for CyclicRealizationError {
    fn from(error: neume_transform::TransformError) -> Self {
        Self::Structure(error.to_string())
    }
}
