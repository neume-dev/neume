//! Deterministic bounded candidate generation and exact global path search.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::sync::Arc;

use neume_cat::correspondence::{FiniteCorrespondenceCategory, WeightedCorrespondenceAlgebra};
use neume_cat::realization_lift::LiftWitnessFor;
use neume_cat::{DistributiveWeightedPathAlgebra, WeightedPathAlgebra};
use neume_constraint::{RuleSet, Violation};
use neume_core::{CanonicalBytes, MidiEvent, Pattern};
use neume_structure::{
    CapabilityName, CorrespondenceId, DiagramId, EntityId, ExtensionField, ExtensionKey,
    ExtensionPayload, ExtensionText, ExtensionValue, InstrumentDemand, MusicalDiagram,
    RealizationId,
};
use neume_transform::TransformTraceStep;
use serde::{Deserialize, Serialize};

use crate::{
    CandidateGeneratorName, CardinalityEvent, CardinalityOperation, ConcreteEntityTrace,
    ConstraintViolation, CorrespondenceRecord, DerivationStep, EntityAssignment, ExactCost,
    ExactQuantity, HardConstraint, HardConstraintKind, RealizationError, RealizationRequest,
    RealizationResult, RejectedCandidate, SoftPolicyKind, SoftPolicyTerm, TieBreakDiagnostic,
};

/// One structural attribution of an existing category-level lift witness.
pub struct ProjectedLift<B>
where
    B: crate::RealizationLiftBackend,
{
    entities: Vec<EntityId>,
    witness: LiftWitnessFor<B>,
    evidence: ExtensionPayload,
}

impl<B> ProjectedLift<B>
where
    B: crate::RealizationLiftBackend,
{
    /// Attach exact entity identities and diagnostic evidence to a lift witness.
    pub fn new(
        entities: impl Into<Vec<EntityId>>,
        witness: LiftWitnessFor<B>,
        evidence: ExtensionPayload,
    ) -> Result<Self, RealizationError> {
        let mut entities = entities.into();
        entities.sort_unstable();
        if entities.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(RealizationError::DuplicateIdentity {
                kind: "lift-witness entity",
            });
        }
        Ok(Self {
            entities,
            witness,
            evidence,
        })
    }
}

/// Projection from structural candidates into an existing admissible-lift system.
pub trait CandidateLiftProjection<B>: Send + Sync
where
    B: crate::RealizationLiftBackend,
{
    /// Produce the category-level witnesses whose hard admissibility is required.
    fn project_lifts(
        &self,
        request: &RealizationRequest,
        candidate: &GeneratedCandidate,
    ) -> Result<Vec<ProjectedLift<B>>, RealizationError>;
}

/// Hard-constraint adapter that calls
/// [`neume_cat::realization_lift::AdmissibleLiftSystem::is_admissible`].
pub struct AdmissibleLiftConstraintAdapter<B, P>
where
    B: crate::RealizationLiftBackend,
{
    backend: B,
    projection: P,
}

impl<B, P> AdmissibleLiftConstraintAdapter<B, P>
where
    B: crate::RealizationLiftBackend,
{
    /// Bind a lawful lift backend to its structural candidate projection.
    #[must_use]
    pub const fn new(backend: B, projection: P) -> Self {
        Self {
            backend,
            projection,
        }
    }
}

impl<B, P> HardConstraintEvaluator for AdmissibleLiftConstraintAdapter<B, P>
where
    B: crate::RealizationLiftBackend + Send + Sync,
    P: CandidateLiftProjection<B>,
{
    fn evaluate(
        &self,
        request: &RealizationRequest,
        constraint: &HardConstraint,
        candidate: &GeneratedCandidate,
    ) -> Result<Vec<ConstraintViolation>, RealizationError> {
        self.projection
            .project_lifts(request, candidate)?
            .into_iter()
            .filter(|projected| !self.backend.is_admissible(&projected.witness))
            .map(|projected| {
                ConstraintViolation::new(
                    constraint.kind().clone(),
                    projected.entities,
                    projected.evidence,
                )
            })
            .collect()
    }
}

/// Named instrument-profile demand made by a candidate assignment.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    try_from = "CandidateInstrumentDemandWire",
    into = "CandidateInstrumentDemandWire"
)]
pub struct CandidateInstrumentDemand {
    entities: Vec<EntityId>,
    profile: CapabilityName,
    demand: InstrumentDemand,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct CandidateInstrumentDemandWire {
    entities: Vec<EntityId>,
    profile: CapabilityName,
    demand: InstrumentDemand,
}

impl CandidateInstrumentDemand {
    /// Construct a demand tied to one or more concrete stable identities.
    pub fn new(
        entities: impl Into<Vec<EntityId>>,
        profile: CapabilityName,
        demand: InstrumentDemand,
    ) -> Result<Self, RealizationError> {
        let mut entities = entities.into();
        entities.sort_unstable();
        if entities.is_empty() {
            return Err(RealizationError::EmptyInstrumentDemandEntities);
        }
        if entities.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(RealizationError::DuplicateIdentity {
                kind: "instrument-demand entity",
            });
        }
        Ok(Self {
            entities,
            profile,
            demand,
        })
    }

    /// Return concrete entities covered by this demand.
    #[must_use]
    pub fn entities(&self) -> &[EntityId] {
        &self.entities
    }

    /// Return the required registered profile.
    #[must_use]
    pub const fn profile(&self) -> &CapabilityName {
        &self.profile
    }

    /// Return backend-neutral range/tuning/position/divisi/output requirements.
    #[must_use]
    pub const fn demand(&self) -> &InstrumentDemand {
        &self.demand
    }
}

impl From<CandidateInstrumentDemand> for CandidateInstrumentDemandWire {
    fn from(value: CandidateInstrumentDemand) -> Self {
        Self {
            entities: value.entities,
            profile: value.profile,
            demand: value.demand,
        }
    }
}

impl TryFrom<CandidateInstrumentDemandWire> for CandidateInstrumentDemand {
    type Error = RealizationError;

    fn try_from(value: CandidateInstrumentDemandWire) -> Result<Self, Self::Error> {
        Self::new(value.entities, value.profile, value.demand)
    }
}

/// A reachable exact path represented as a canonical sum of rational terms.
///
/// Keeping the terms instead of repeatedly collapsing them into a fixed-width
/// rational lets the category adapter compose arbitrarily long bounded paths
/// without overflow. Search results are still collapsed through checked
/// [`ExactCost`] arithmetic before they cross the serialization boundary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExactPathWeight {
    /// Hard infeasibility.
    Unreachable,
    /// Reachable path with canonical non-zero summands.
    Reachable(Vec<ExactQuantity>),
}

impl ExactPathWeight {
    fn reachable(mut terms: Vec<ExactQuantity>) -> Self {
        terms.retain(|term| term.numerator() != 0);
        terms.sort();
        Self::Reachable(terms)
    }

    fn cmp_reachable(left: &[ExactQuantity], right: &[ExactQuantity]) -> Ordering {
        let mut left_numerator = neume_cat::instances::weighted_path::Natural::zero();
        let mut right_numerator = neume_cat::instances::weighted_path::Natural::zero();
        for term in left {
            let mut contribution =
                neume_cat::instances::weighted_path::Natural::from(term.numerator());
            for denominator in left
                .iter()
                .filter(|candidate| !std::ptr::eq(*candidate, term))
                .map(|candidate| candidate.denominator())
                .chain(right.iter().map(|candidate| candidate.denominator()))
            {
                contribution = contribution.times_u64(denominator);
            }
            left_numerator = left_numerator.plus(&contribution);
        }
        for term in right {
            let mut contribution =
                neume_cat::instances::weighted_path::Natural::from(term.numerator());
            for denominator in right
                .iter()
                .filter(|candidate| !std::ptr::eq(*candidate, term))
                .map(|candidate| candidate.denominator())
                .chain(left.iter().map(|candidate| candidate.denominator()))
            {
                contribution = contribution.times_u64(denominator);
            }
            right_numerator = right_numerator.plus(&contribution);
        }
        left_numerator.cmp(&right_numerator)
    }
}

/// Tropical exact-cost algebra used by correspondence composition and DP.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExactPathAlgebra;

impl WeightedPathAlgebra for ExactPathAlgebra {
    type Weight = ExactPathWeight;

    fn zero(&self) -> Self::Weight {
        ExactPathWeight::Unreachable
    }

    fn one(&self) -> Self::Weight {
        ExactPathWeight::Reachable(Vec::new())
    }

    fn sequential(&self, left: &Self::Weight, right: &Self::Weight) -> Self::Weight {
        match (left, right) {
            (ExactPathWeight::Reachable(left), ExactPathWeight::Reachable(right)) => {
                ExactPathWeight::reachable(left.iter().chain(right).copied().collect())
            }
            _ => ExactPathWeight::Unreachable,
        }
    }

    fn alternative(&self, left: &Self::Weight, right: &Self::Weight) -> Self::Weight {
        match (left, right) {
            (ExactPathWeight::Unreachable, other) | (other, ExactPathWeight::Unreachable) => {
                other.clone()
            }
            (ExactPathWeight::Reachable(left_terms), ExactPathWeight::Reachable(right_terms)) => {
                match ExactPathWeight::cmp_reachable(left_terms, right_terms)
                    .then_with(|| left_terms.cmp(right_terms))
                {
                    Ordering::Greater => right.clone(),
                    Ordering::Less | Ordering::Equal => left.clone(),
                }
            }
        }
    }
}

impl DistributiveWeightedPathAlgebra for ExactPathAlgebra {}

/// One generated concrete candidate and its abstract correspondence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneratedCandidate {
    generator: CandidateGeneratorName,
    concrete: MusicalDiagram,
    correspondence: CorrespondenceRecord,
    assignments: Vec<EntityAssignment>,
    instrument_demands: Vec<CandidateInstrumentDemand>,
    cardinality_events: Vec<CardinalityEvent>,
    description: ExtensionPayload,
}

impl GeneratedCandidate {
    /// Construct and validate one candidate against a complete request.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        request: &RealizationRequest,
        generator: CandidateGeneratorName,
        concrete: MusicalDiagram,
        correspondence: CorrespondenceRecord,
        mut assignments: Vec<EntityAssignment>,
        mut instrument_demands: Vec<CandidateInstrumentDemand>,
        cardinality_events: Vec<CardinalityEvent>,
        description: ExtensionPayload,
    ) -> Result<Self, RealizationError> {
        if correspondence.source_diagram_id() != request.abstract_material().id()
            || correspondence.target_diagram_id() != concrete.id()
        {
            return Err(RealizationError::CorrespondenceDiagramMismatch);
        }
        if concrete.scope().model_id() != request.target_model().id() {
            return Err(RealizationError::CandidateTargetMismatch);
        }
        if request
            .capabilities()
            .max_simultaneous_entities()
            .is_some_and(|maximum| concrete.entities().count() > maximum as usize)
        {
            return Err(RealizationError::CandidateExceedsCapabilities);
        }
        for anchor in request.anchors() {
            if concrete.entity(anchor.concrete_entity()).is_none()
                || !correspondence.branches().iter().any(|branch| {
                    branch.source() == anchor.abstract_entity()
                        && branch.target() == anchor.concrete_entity()
                })
            {
                return Err(RealizationError::UnsatisfiedAnchor {
                    abstract_entity: anchor.abstract_entity(),
                    concrete_entity: anchor.concrete_entity(),
                });
            }
        }
        validate_cardinality_events(&correspondence, &cardinality_events)?;
        assignments.sort_by(|left, right| {
            (left.entity_id(), left.role()).cmp(&(right.entity_id(), right.role()))
        });
        if let Some(pair) = assignments.windows(2).find(|pair| {
            pair[0].entity_id() == pair[1].entity_id() && pair[0].role() == pair[1].role()
        }) {
            return Err(RealizationError::DuplicateAssignment {
                entity_id: pair[0].entity_id(),
                role: pair[0].role().clone(),
            });
        }
        if let Some(assignment) = assignments
            .iter()
            .find(|assignment| concrete.entity(assignment.entity_id()).is_none())
        {
            return Err(RealizationError::MissingEntity {
                side: "candidate assignment",
                entity_id: assignment.entity_id(),
            });
        }
        instrument_demands.sort_by(|left, right| {
            (left.profile(), left.entities()).cmp(&(right.profile(), right.entities()))
        });
        if instrument_demands.windows(2).any(|pair| {
            pair[0].profile() == pair[1].profile() && pair[0].entities() == pair[1].entities()
        }) {
            return Err(RealizationError::DuplicateInstrumentDemand);
        }
        if let Some(demand) = instrument_demands.iter().find(|demand| {
            demand
                .entities()
                .iter()
                .any(|entity| concrete.entity(*entity).is_none())
        }) {
            return Err(RealizationError::MissingEntity {
                side: "instrument demand",
                entity_id: demand.entities()[0],
            });
        }
        let category =
            FiniteCorrespondenceCategory::new(WeightedCorrespondenceAlgebra::new(ExactPathAlgebra));
        correspondence.to_finite_correspondence(
            request.abstract_material(),
            &concrete,
            &category,
            |_| ExactPathWeight::Reachable(Vec::new()),
        )?;
        Ok(Self {
            generator,
            concrete,
            correspondence,
            assignments,
            instrument_demands,
            cardinality_events,
            description,
        })
    }

    /// Return the registered generator that produced this candidate.
    #[must_use]
    pub const fn generator(&self) -> &CandidateGeneratorName {
        &self.generator
    }

    /// Return the concrete structural candidate.
    #[must_use]
    pub const fn concrete(&self) -> &MusicalDiagram {
        &self.concrete
    }

    /// Return its abstract-to-concrete correspondence.
    #[must_use]
    pub const fn correspondence(&self) -> &CorrespondenceRecord {
        &self.correspondence
    }

    /// Return concrete assignments.
    #[must_use]
    pub fn assignments(&self) -> &[EntityAssignment] {
        &self.assignments
    }

    /// Return named instrument-profile demands checked before soft scoring.
    #[must_use]
    pub fn instrument_demands(&self) -> &[CandidateInstrumentDemand] {
        &self.instrument_demands
    }

    /// Return explicit abstract-to-concrete cardinality events.
    #[must_use]
    pub fn cardinality_events(&self) -> &[CardinalityEvent] {
        &self.cardinality_events
    }

    /// Return the structural description used in diagnostics.
    #[must_use]
    pub const fn description(&self) -> &ExtensionPayload {
        &self.description
    }
}

/// One candidate-to-candidate transition in a progression.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CandidateTransition {
    correspondence: CorrespondenceRecord,
    cardinality_events: Vec<CardinalityEvent>,
}

impl CandidateTransition {
    /// Construct a validated concrete transition.
    pub fn new(
        source: &MusicalDiagram,
        target: &MusicalDiagram,
        correspondence: CorrespondenceRecord,
        cardinality_events: Vec<CardinalityEvent>,
    ) -> Result<Self, RealizationError> {
        if correspondence.source_diagram_id() != source.id()
            || correspondence.target_diagram_id() != target.id()
        {
            return Err(RealizationError::CorrespondenceDiagramMismatch);
        }
        validate_cardinality_events(&correspondence, &cardinality_events)?;
        Ok(Self {
            correspondence,
            cardinality_events,
        })
    }

    /// Return transition correspondence.
    #[must_use]
    pub const fn correspondence(&self) -> &CorrespondenceRecord {
        &self.correspondence
    }

    /// Return changing-cardinality evidence.
    #[must_use]
    pub fn cardinality_events(&self) -> &[CardinalityEvent] {
        &self.cardinality_events
    }
}

fn validate_cardinality_events(
    correspondence: &CorrespondenceRecord,
    events: &[CardinalityEvent],
) -> Result<(), RealizationError> {
    for event in events {
        if event
            .sources()
            .iter()
            .any(|source| !correspondence.source_entities().contains(source))
            || event
                .targets()
                .iter()
                .any(|target| !correspondence.target_entities().contains(target))
        {
            return Err(RealizationError::CardinalityEndpointOutsideCarrier);
        }
        let related = |source, target| {
            correspondence
                .branches()
                .iter()
                .any(|branch| branch.source() == source && branch.target() == target)
        };
        let valid = match event.operation() {
            CardinalityOperation::Entry => event.targets().iter().all(|target| {
                correspondence
                    .branches()
                    .iter()
                    .all(|branch| branch.target() != *target)
            }),
            CardinalityOperation::Exit | CardinalityOperation::Omission => {
                event.sources().iter().all(|source| {
                    correspondence
                        .branches()
                        .iter()
                        .all(|branch| branch.source() != *source)
                })
            }
            _ => event.sources().iter().all(|source| {
                event
                    .targets()
                    .iter()
                    .all(|target| related(*source, *target))
            }),
        };
        if !valid {
            return Err(RealizationError::CardinalityEvidenceMismatch);
        }
    }
    Ok(())
}

/// Candidate layer returned by one registered bounded generator.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneratedLayer {
    candidates: Vec<GeneratedCandidate>,
    transitions: Vec<CandidateTransition>,
}

impl GeneratedLayer {
    /// Canonicalize a finite candidate layer.
    pub fn new(
        mut candidates: Vec<GeneratedCandidate>,
        mut transitions: Vec<CandidateTransition>,
    ) -> Result<Self, RealizationError> {
        candidates.sort_by_key(|candidate| candidate.concrete.id());
        if candidates
            .windows(2)
            .any(|pair| pair[0].concrete.id() == pair[1].concrete.id())
        {
            return Err(RealizationError::DuplicateCandidate);
        }
        transitions.sort_by_key(|transition| {
            (
                transition.correspondence.source_diagram_id(),
                transition.correspondence.target_diagram_id(),
            )
        });
        if transitions.windows(2).any(|pair| {
            pair[0].correspondence.source_diagram_id() == pair[1].correspondence.source_diagram_id()
                && pair[0].correspondence.target_diagram_id()
                    == pair[1].correspondence.target_diagram_id()
        }) {
            return Err(RealizationError::DuplicateCandidateTransition);
        }
        Ok(Self {
            candidates,
            transitions,
        })
    }

    /// Return candidates in stable diagram-ID order.
    #[must_use]
    pub fn candidates(&self) -> &[GeneratedCandidate] {
        &self.candidates
    }

    /// Return incoming transitions in stable endpoint order.
    #[must_use]
    pub fn transitions(&self) -> &[CandidateTransition] {
        &self.transitions
    }
}

/// Deterministic finite candidate source.
pub trait CandidateGenerator: Send + Sync {
    /// Stable registry name.
    fn name(&self) -> &CandidateGeneratorName;

    /// Strict upper bound for candidates returned at one position.
    fn maximum_candidates(&self) -> usize;

    /// Generate one position, optionally relating it to preceding candidates.
    fn generate(
        &self,
        request: &RealizationRequest,
        position: usize,
        preceding: &[GeneratedCandidate],
    ) -> Result<GeneratedLayer, RealizationError>;
}

/// Data-backed bounded generator useful for packages and deterministic fixtures.
#[derive(Clone, Debug)]
pub struct BoundedCandidateGenerator {
    name: CandidateGeneratorName,
    maximum_candidates: usize,
    layers: Vec<GeneratedLayer>,
}

impl BoundedCandidateGenerator {
    /// Construct a generator with one immutable layer per progression position.
    pub fn new(
        name: CandidateGeneratorName,
        maximum_candidates: usize,
        layers: Vec<GeneratedLayer>,
    ) -> Result<Self, RealizationError> {
        if maximum_candidates == 0 {
            return Err(RealizationError::ZeroCandidateBound);
        }
        if layers
            .iter()
            .any(|layer| layer.candidates.len() > maximum_candidates)
        {
            return Err(RealizationError::CandidateBoundExceeded {
                generator: name,
                bound: maximum_candidates,
            });
        }
        Ok(Self {
            name,
            maximum_candidates,
            layers,
        })
    }
}

impl CandidateGenerator for BoundedCandidateGenerator {
    fn name(&self) -> &CandidateGeneratorName {
        &self.name
    }

    fn maximum_candidates(&self) -> usize {
        self.maximum_candidates
    }

    fn generate(
        &self,
        _request: &RealizationRequest,
        position: usize,
        _preceding: &[GeneratedCandidate],
    ) -> Result<GeneratedLayer, RealizationError> {
        self.layers
            .get(position)
            .cloned()
            .ok_or(RealizationError::MissingCandidateLayer {
                generator: self.name.clone(),
                position,
            })
    }
}

/// Canonical registry of candidate generators.
#[derive(Default)]
pub struct CandidateGeneratorRegistry {
    generators: BTreeMap<CandidateGeneratorName, Arc<dyn CandidateGenerator>>,
}

impl CandidateGeneratorRegistry {
    /// Construct an empty registry.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            generators: BTreeMap::new(),
        }
    }

    /// Register one uniquely named generator.
    pub fn register(
        &mut self,
        generator: impl CandidateGenerator + 'static,
    ) -> Result<(), RealizationError> {
        let name = generator.name().clone();
        if self
            .generators
            .insert(name.clone(), Arc::new(generator))
            .is_some()
        {
            return Err(RealizationError::DuplicateCandidateGenerator { name });
        }
        Ok(())
    }

    fn generate(
        &self,
        request: &RealizationRequest,
        position: usize,
        preceding: &[GeneratedCandidate],
    ) -> Result<GeneratedLayer, RealizationError> {
        if self.generators.is_empty() {
            return Err(RealizationError::NoCandidateGenerators);
        }
        let mut candidates = Vec::new();
        let mut transitions = Vec::new();
        for generator in self.generators.values() {
            let layer = generator.generate(request, position, preceding)?;
            if layer.candidates.len() > generator.maximum_candidates() {
                return Err(RealizationError::CandidateBoundExceeded {
                    generator: generator.name().clone(),
                    bound: generator.maximum_candidates(),
                });
            }
            candidates.extend(layer.candidates);
            transitions.extend(layer.transitions);
        }
        GeneratedLayer::new(candidates, transitions)
    }
}

/// Evaluate one named mandatory predicate.
pub trait HardConstraintEvaluator: Send + Sync {
    /// Evaluate a candidate. Empty means feasible.
    fn evaluate(
        &self,
        request: &RealizationRequest,
        constraint: &HardConstraint,
        candidate: &GeneratedCandidate,
    ) -> Result<Vec<ConstraintViolation>, RealizationError>;
}

/// Registry that keeps hard feasibility separate from soft scoring.
#[derive(Default)]
pub struct HardConstraintRegistry {
    evaluators: BTreeMap<HardConstraintKind, Arc<dyn HardConstraintEvaluator>>,
}

impl HardConstraintRegistry {
    /// Construct an empty registry.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            evaluators: BTreeMap::new(),
        }
    }

    /// Register one evaluator under its exact policy kind.
    pub fn register(
        &mut self,
        kind: HardConstraintKind,
        evaluator: impl HardConstraintEvaluator + 'static,
    ) -> Result<(), RealizationError> {
        if self
            .evaluators
            .insert(kind.clone(), Arc::new(evaluator))
            .is_some()
        {
            return Err(RealizationError::DuplicateHardEvaluator { kind });
        }
        Ok(())
    }
}

/// Projection from a theory-neutral candidate into the existing MIDI checker.
pub trait ConstraintPatternProjection: Send + Sync {
    /// Produce scheduled patterns and an exact voice-to-entity map.
    fn project(
        &self,
        request: &RealizationRequest,
        candidate: &GeneratedCandidate,
    ) -> Result<ProjectedConstraintPatterns, RealizationError>;
}

/// Concrete checker input plus structural identity recovery.
#[derive(Clone, Debug, PartialEq)]
pub struct ProjectedConstraintPatterns {
    /// Existing `neume-constraint` checker input.
    pub voices: BTreeMap<String, Pattern<MidiEvent>>,
    /// Stable entity represented by each scheduled voice.
    pub voice_entities: BTreeMap<neume_constraint::VoiceId, EntityId>,
}

/// Typed hard-policy adapter over [`neume_constraint::RuleSet`].
pub struct RuleSetConstraintAdapter<P> {
    rules: RuleSet,
    projection: P,
}

impl<P> RuleSetConstraintAdapter<P> {
    /// Bind one existing rule set to a theory-specific projection.
    #[must_use]
    pub const fn new(rules: RuleSet, projection: P) -> Self {
        Self { rules, projection }
    }
}

impl<P> HardConstraintEvaluator for RuleSetConstraintAdapter<P>
where
    P: ConstraintPatternProjection,
{
    fn evaluate(
        &self,
        request: &RealizationRequest,
        constraint: &HardConstraint,
        candidate: &GeneratedCandidate,
    ) -> Result<Vec<ConstraintViolation>, RealizationError> {
        let projected = self.projection.project(request, candidate)?;
        self.rules
            .check(&projected.voices)
            .into_iter()
            .map(|violation| {
                constraint_violation_from_rule(
                    constraint.kind().clone(),
                    violation,
                    &projected.voice_entities,
                )
            })
            .collect()
    }
}

fn constraint_violation_from_rule(
    kind: HardConstraintKind,
    violation: Violation,
    voice_entities: &BTreeMap<neume_constraint::VoiceId, EntityId>,
) -> Result<ConstraintViolation, RealizationError> {
    let entities = violation
        .voices
        .iter()
        .map(|voice| {
            voice_entities.get(voice).copied().ok_or_else(|| {
                RealizationError::MissingConstraintVoice {
                    voice: voice.as_str().to_owned(),
                }
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let evidence = ExtensionPayload::from_fields([
        extension_field(
            "rule_set",
            ExtensionValue::Text(ExtensionText::new(violation.rule_set)?),
        )?,
        extension_field(
            "rule_index",
            ExtensionValue::Count(
                u64::try_from(violation.rule_index)
                    .map_err(|_| RealizationError::ExactArithmeticOverflow)?,
            ),
        )?,
        extension_field("tick", ExtensionValue::Integer(violation.tick))?,
        extension_field(
            "violation",
            ExtensionValue::Text(ExtensionText::new(format!("{:?}", violation.kind))?),
        )?,
    ])?;
    ConstraintViolation::new(kind, entities, evidence)
}

fn extension_field(key: &str, value: ExtensionValue) -> Result<ExtensionField, RealizationError> {
    Ok(ExtensionField::new(ExtensionKey::new(key)?, value))
}

/// Evaluate one named soft preference independently of hard feasibility.
pub trait SoftPolicyEvaluator: Send + Sync {
    /// Unweighted local candidate cost.
    fn local_cost(
        &self,
        request: &RealizationRequest,
        term: &SoftPolicyTerm,
        candidate: &GeneratedCandidate,
    ) -> Result<ExactCost, RealizationError>;

    /// Unweighted transition cost.
    fn transition_cost(
        &self,
        request: &RealizationRequest,
        term: &SoftPolicyTerm,
        preceding: &GeneratedCandidate,
        candidate: &GeneratedCandidate,
        transition: &CandidateTransition,
    ) -> Result<ExactCost, RealizationError>;

    /// Exact deterministic tie key, distinct from weighted soft cost.
    fn tie_break_value(
        &self,
        request: &RealizationRequest,
        term: &SoftPolicyTerm,
        candidate: &GeneratedCandidate,
    ) -> Result<ExactQuantity, RealizationError> {
        Ok(self.local_cost(request, term, candidate)?.quantity())
    }
}

/// Registry of independently named soft-policy evaluators.
#[derive(Default)]
pub struct SoftPolicyRegistry {
    evaluators: BTreeMap<SoftPolicyKind, Arc<dyn SoftPolicyEvaluator>>,
}

impl SoftPolicyRegistry {
    /// Construct an empty registry.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            evaluators: BTreeMap::new(),
        }
    }

    /// Register one evaluator under its exact policy kind.
    pub fn register(
        &mut self,
        kind: SoftPolicyKind,
        evaluator: impl SoftPolicyEvaluator + 'static,
    ) -> Result<(), RealizationError> {
        if self
            .evaluators
            .insert(kind.clone(), Arc::new(evaluator))
            .is_some()
        {
            return Err(RealizationError::DuplicateSoftEvaluator { kind });
        }
        Ok(())
    }
}

/// Exact contribution of one named policy term.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NamedCost {
    policy: SoftPolicyKind,
    unweighted: ExactCost,
    weight: ExactQuantity,
    weighted: ExactCost,
}

impl NamedCost {
    fn new(
        policy: SoftPolicyKind,
        unweighted: ExactCost,
        weight: ExactQuantity,
    ) -> Result<Self, RealizationError> {
        Ok(Self {
            policy,
            unweighted,
            weight,
            weighted: unweighted.checked_weight(weight)?,
        })
    }

    /// Return policy name.
    #[must_use]
    pub const fn policy(&self) -> &SoftPolicyKind {
        &self.policy
    }

    /// Return raw evaluator cost.
    #[must_use]
    pub const fn unweighted(&self) -> ExactCost {
        self.unweighted
    }

    /// Return declared policy weight.
    #[must_use]
    pub const fn weight(&self) -> ExactQuantity {
        self.weight
    }

    /// Return exact weighted contribution.
    #[must_use]
    pub const fn weighted(&self) -> ExactCost {
        self.weighted
    }
}

/// One chosen candidate with its exact local cost breakdown.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectedCandidate {
    id: RealizationId,
    request_id: RealizationId,
    candidate: GeneratedCandidate,
    local_costs: Vec<NamedCost>,
}

impl SelectedCandidate {
    /// Return the stable identity of this selected candidate result.
    #[must_use]
    pub const fn id(&self) -> RealizationId {
        self.id
    }

    /// Return the request satisfied at this position.
    #[must_use]
    pub const fn request_id(&self) -> RealizationId {
        self.request_id
    }

    /// Return chosen concrete candidate and correspondence.
    #[must_use]
    pub const fn candidate(&self) -> &GeneratedCandidate {
        &self.candidate
    }

    /// Return named local costs.
    #[must_use]
    pub fn local_costs(&self) -> &[NamedCost] {
        &self.local_costs
    }
}

/// One feasible candidate retained in deterministic local audition order.
///
/// This is deliberately position-local evidence. The globally selected path
/// remains authoritative when transition costs make a different combination
/// optimal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RankedCandidateEvidence {
    position: usize,
    request_id: RealizationId,
    rank: usize,
    candidate: GeneratedCandidate,
    local_costs: Vec<NamedCost>,
    local_total: ExactCost,
}

impl RankedCandidateEvidence {
    /// Return the zero-based progression position.
    #[must_use]
    pub const fn position(&self) -> usize {
        self.position
    }

    /// Return the immutable request ranked at this position.
    #[must_use]
    pub const fn request_id(&self) -> RealizationId {
        self.request_id
    }

    /// Return the one-based deterministic local rank.
    #[must_use]
    pub const fn rank(&self) -> usize {
        self.rank
    }

    /// Return the feasible structural candidate.
    #[must_use]
    pub const fn candidate(&self) -> &GeneratedCandidate {
        &self.candidate
    }

    /// Return the named local cost contributions.
    #[must_use]
    pub fn local_costs(&self) -> &[NamedCost] {
        &self.local_costs
    }

    /// Return the exact locally weighted total.
    #[must_use]
    pub const fn local_total(&self) -> ExactCost {
        self.local_total
    }
}

/// Auditable bounded-search counts.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchSummary {
    /// Number of generated candidates before hard feasibility.
    pub generated_candidates: usize,
    /// Number rejected by at least one hard rule.
    pub rejected_candidates: usize,
    /// Number admitted to soft scoring.
    pub feasible_candidates: usize,
    /// Number of candidate transitions whose costs were evaluated.
    pub evaluated_transitions: usize,
    /// Number of repeated transition-cost requests served from the exact cache.
    pub transition_cost_cache_hits: usize,
    /// Number of partial paths discarded because a better path reached the same state.
    pub dominated_paths: usize,
}

/// One immutable decision in the globally selected candidate path.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectionDerivation {
    position: usize,
    request_id: RealizationId,
    generator: CandidateGeneratorName,
    concrete_diagram_id: DiagramId,
    abstract_correspondence_id: CorrespondenceId,
    incoming_correspondence_id: Option<CorrespondenceId>,
}

impl SelectionDerivation {
    /// Return zero-based progression position.
    #[must_use]
    pub const fn position(&self) -> usize {
        self.position
    }

    /// Return the request decided at this position.
    #[must_use]
    pub const fn request_id(&self) -> RealizationId {
        self.request_id
    }

    /// Return the registered generator responsible for the candidate.
    #[must_use]
    pub const fn generator(&self) -> &CandidateGeneratorName {
        &self.generator
    }

    /// Return chosen concrete diagram identity.
    #[must_use]
    pub const fn concrete_diagram_id(&self) -> DiagramId {
        self.concrete_diagram_id
    }

    /// Return the abstract-to-concrete correspondence identity.
    #[must_use]
    pub const fn abstract_correspondence_id(&self) -> CorrespondenceId {
        self.abstract_correspondence_id
    }

    /// Return the chosen incoming transition correspondence, when non-initial.
    #[must_use]
    pub const fn incoming_correspondence_id(&self) -> Option<CorrespondenceId> {
        self.incoming_correspondence_id
    }
}

/// Complete exact result of bounded realization search.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RealizationSearchResult {
    selected: Vec<SelectedCandidate>,
    ranked_candidates: Vec<RankedCandidateEvidence>,
    transitions: Vec<CandidateTransition>,
    derivation: Vec<SelectionDerivation>,
    total_cost: ExactCost,
    named_costs: Vec<NamedCost>,
    rejected_candidates: Vec<RejectedCandidate>,
    summary: SearchSummary,
    tie_break_diagnostics: Vec<TieBreakDiagnostic>,
}

impl RealizationSearchResult {
    /// Return chosen candidates in progression order.
    #[must_use]
    pub fn selected(&self) -> &[SelectedCandidate] {
        &self.selected
    }

    /// Return every feasible candidate in position and local-cost order.
    #[must_use]
    pub fn ranked_candidates(&self) -> &[RankedCandidateEvidence] {
        &self.ranked_candidates
    }

    /// Return concrete correspondences between adjacent selections.
    #[must_use]
    pub fn transitions(&self) -> &[CandidateTransition] {
        &self.transitions
    }

    /// Return the immutable selected-path derivation.
    #[must_use]
    pub fn derivation(&self) -> &[SelectionDerivation] {
        &self.derivation
    }

    /// Return exact total soft cost.
    #[must_use]
    pub const fn total_cost(&self) -> ExactCost {
        self.total_cost
    }

    /// Return exact named global cost breakdown.
    #[must_use]
    pub fn named_costs(&self) -> &[NamedCost] {
        &self.named_costs
    }

    /// Return every hard-rejected candidate with exact rule/entity evidence.
    #[must_use]
    pub fn rejected_candidates(&self) -> &[RejectedCandidate] {
        &self.rejected_candidates
    }

    /// Return bounded search counts.
    #[must_use]
    pub const fn summary(&self) -> &SearchSummary {
        &self.summary
    }

    /// Return deterministic equal-cost explanations.
    #[must_use]
    pub fn tie_break_diagnostics(&self) -> &[TieBreakDiagnostic] {
        &self.tie_break_diagnostics
    }

    /// Finalize one selected candidate into the fully traced structural result
    /// accepted by registered materializers.
    ///
    /// The singular result's cost is intentionally the selected candidate's
    /// local weighted cost. Incoming transition costs and whole-path totals
    /// remain on this search result because assigning either to one endpoint
    /// would be an arbitrary loss of path-level semantics.
    ///
    /// # Errors
    ///
    /// Returns an error when `position` is absent, `request` is not the
    /// selected request, or generated evidence cannot satisfy the complete
    /// [`RealizationResult`] invariants.
    pub fn finalize(
        &self,
        position: usize,
        request: &RealizationRequest,
    ) -> Result<RealizationResult, RealizationError> {
        let selected = self
            .selected
            .get(position)
            .ok_or(RealizationError::MissingSelectedPosition { position })?;
        if selected.request_id != request.id() {
            return Err(RealizationError::SelectedRequestMismatch {
                selected: selected.request_id,
                supplied: request.id(),
            });
        }
        self.finalize_candidate(request, &selected.candidate, &selected.local_costs)
    }

    /// Finalize one locally ranked feasible candidate for audition.
    ///
    /// This does not replace the globally selected path. It creates a complete
    /// provenance-bearing result for a temporary audition through the same
    /// registered materializer used by the selected result.
    ///
    /// # Errors
    ///
    /// Returns an error when the position or one-based rank is absent, the
    /// request identity differs, or the retained evidence cannot satisfy the
    /// complete result invariants.
    pub fn finalize_ranked(
        &self,
        position: usize,
        rank: usize,
        request: &RealizationRequest,
    ) -> Result<RealizationResult, RealizationError> {
        let ranked = self
            .ranked_candidates
            .iter()
            .find(|candidate| candidate.position == position && candidate.rank == rank)
            .ok_or(RealizationError::MissingRankedCandidate { position, rank })?;
        if ranked.request_id != request.id() {
            return Err(RealizationError::SelectedRequestMismatch {
                selected: ranked.request_id,
                supplied: request.id(),
            });
        }
        self.finalize_candidate(request, &ranked.candidate, &ranked.local_costs)
    }

    fn finalize_candidate(
        &self,
        request: &RealizationRequest,
        candidate: &GeneratedCandidate,
        local_costs: &[NamedCost],
    ) -> Result<RealizationResult, RealizationError> {
        let trace_step = TransformTraceStep::new(
            request.id(),
            request.abstract_material().scope().context_id(),
            request.transform().clone(),
            request
                .abstract_material()
                .entities()
                .map(neume_structure::Entity::id),
            candidate
                .concrete
                .entities()
                .map(neume_structure::Entity::id),
            request.provenance().package().clone(),
            candidate.description.clone(),
        )
        .map_err(|error| RealizationError::InvalidDiagnosticPayload(error.to_string()))?;
        let derivation = DerivationStep::new(
            request.id(),
            Vec::new(),
            trace_step.clone(),
            candidate.description.clone(),
            request.provenance().clone(),
        )?;
        let traces = candidate
            .concrete
            .entities()
            .map(|entity| {
                ConcreteEntityTrace::new(
                    entity.id(),
                    candidate
                        .correspondence
                        .branches()
                        .iter()
                        .filter(|branch| branch.target() == entity.id())
                        .map(crate::CorrespondenceBranch::source)
                        .collect::<Vec<_>>(),
                    candidate.correspondence.id(),
                    derivation.id(),
                    trace_step.id(),
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        let cost = local_costs
            .iter()
            .try_fold(ExactCost::zero(), |total, named| {
                total.checked_add(named.weighted())
            })?;
        RealizationResult::new(
            request,
            request.abstract_material(),
            candidate.concrete.clone(),
            candidate.correspondence.clone(),
            [derivation],
            traces,
            candidate.assignments.clone(),
            cost,
            self.tie_break_diagnostics.clone(),
            request.provenance().clone(),
        )
    }
}

#[derive(Clone)]
struct PathState {
    candidate_index: usize,
    chosen_indices: Vec<usize>,
    chosen_transitions: Vec<CandidateTransition>,
    local_costs: Vec<Vec<NamedCost>>,
    named_totals: BTreeMap<SoftPolicyKind, (ExactCost, ExactQuantity)>,
    total: ExactCost,
    tie_values: Vec<ExactQuantity>,
    seed_key: u64,
}

/// Deterministic realization engine with separate generator/hard/soft registries.
pub struct RealizationEngine {
    /// Registered bounded candidate sources.
    pub generators: CandidateGeneratorRegistry,
    /// Registered mandatory predicates.
    pub hard_constraints: HardConstraintRegistry,
    /// Registered named soft evaluators.
    pub soft_policies: SoftPolicyRegistry,
}

impl RealizationEngine {
    /// Construct an engine from explicit registries.
    #[must_use]
    pub const fn new(
        generators: CandidateGeneratorRegistry,
        hard_constraints: HardConstraintRegistry,
        soft_policies: SoftPolicyRegistry,
    ) -> Self {
        Self {
            generators,
            hard_constraints,
            soft_policies,
        }
    }

    /// Run exact dynamic programming over a finite progression.
    pub fn realize(
        &self,
        requests: &[RealizationRequest],
    ) -> Result<RealizationSearchResult, RealizationError> {
        if requests.is_empty() {
            return Err(RealizationError::EmptyRealizationProgression);
        }
        let mut summary = SearchSummary::default();
        let mut rejected = Vec::new();
        let mut feasible_layers = Vec::with_capacity(requests.len());
        let mut transition_layers = Vec::with_capacity(requests.len());
        let mut preceding_generated = Vec::new();

        for (position, request) in requests.iter().enumerate() {
            let generated = self
                .generators
                .generate(request, position, &preceding_generated)?;
            let generated_count = generated.candidates.len();
            summary.generated_candidates += generated_count;
            preceding_generated.clone_from(&generated.candidates);
            let mut feasible = Vec::new();
            for candidate in generated.candidates {
                let mut violations = capability_violations(request, &candidate)?;
                for constraint in request.policy().hard_constraints() {
                    let evaluator = self
                        .hard_constraints
                        .evaluators
                        .get(constraint.kind())
                        .ok_or_else(|| RealizationError::MissingHardEvaluator {
                            kind: constraint.kind().clone(),
                        })?;
                    violations.extend(evaluator.evaluate(request, constraint, &candidate)?);
                }
                violations.sort_by(|left, right| {
                    (left.constraint(), left.entities())
                        .cmp(&(right.constraint(), right.entities()))
                });
                if violations.is_empty() {
                    feasible.push(candidate);
                } else {
                    rejected.push(RejectedCandidate::new(
                        request.id(),
                        candidate.description.clone(),
                        violations,
                        Vec::new(),
                    )?);
                }
            }
            summary.rejected_candidates += generated_count - feasible.len();
            summary.feasible_candidates += feasible.len();
            if feasible.is_empty() {
                return Err(RealizationError::NoFeasibleCandidates { position });
            }
            feasible_layers.push(feasible);
            transition_layers.push(generated.transitions);
        }

        let mut states = self.initial_states(&requests[0], &feasible_layers[0])?;
        for position in 1..requests.len() {
            let request = &requests[position];
            let current = &feasible_layers[position];
            let preceding = &feasible_layers[position - 1];
            let transitions = &transition_layers[position];
            let mut transition_cost_cache: BTreeMap<(DiagramId, DiagramId), Vec<NamedCost>> =
                BTreeMap::new();
            let mut next = Vec::new();
            for (candidate_index, candidate) in current.iter().enumerate() {
                let local_costs = self.local_costs(request, candidate)?;
                let local_tie = self.tie_values(request, candidate)?;
                let mut best: Option<PathState> = None;
                for state in &states {
                    let previous = &preceding[state.candidate_index];
                    let Some(transition) = transitions.iter().find(|transition| {
                        transition.correspondence.source_diagram_id() == previous.concrete.id()
                            && transition.correspondence.target_diagram_id()
                                == candidate.concrete.id()
                    }) else {
                        continue;
                    };
                    let cache_key = (previous.concrete.id(), candidate.concrete.id());
                    let transition_costs =
                        if let Some(costs) = transition_cost_cache.get(&cache_key) {
                            summary.transition_cost_cache_hits += 1;
                            costs.clone()
                        } else {
                            summary.evaluated_transitions += 1;
                            let costs =
                                self.transition_costs(request, previous, candidate, transition)?;
                            transition_cost_cache.insert(cache_key, costs.clone());
                            costs
                        };
                    let mut contender = state.clone();
                    contender.candidate_index = candidate_index;
                    contender.chosen_indices.push(candidate_index);
                    contender.chosen_transitions.push(transition.clone());
                    contender.local_costs.push(local_costs.clone());
                    accumulate_named(&mut contender, &local_costs)?;
                    accumulate_named(&mut contender, &transition_costs)?;
                    contender.tie_values = add_vectors(&contender.tie_values, &local_tie)?;
                    contender.seed_key = mix_seed(
                        contender.seed_key,
                        request.seed_path().root_seed(),
                        candidate.concrete.id(),
                    );
                    if best
                        .as_ref()
                        .is_none_or(|best| compare_states(&contender, best) == Ordering::Less)
                    {
                        if best.is_some() {
                            summary.dominated_paths += 1;
                        }
                        best = Some(contender);
                    } else {
                        summary.dominated_paths += 1;
                    }
                }
                next.push(best.ok_or(RealizationError::NoReachableCandidate { position })?);
            }
            states = next;
        }
        states.sort_by(compare_states);
        let best = states
            .first()
            .cloned()
            .ok_or(RealizationError::NoReachableCandidate {
                position: requests.len() - 1,
            })?;
        let tie_break_diagnostics = tie_diagnostics(&best, &states, requests.last().unwrap())?;
        let mut ranked_candidates = Vec::new();
        for (position, candidates) in feasible_layers.iter().enumerate() {
            let request = &requests[position];
            let mut rows = candidates
                .iter()
                .map(|candidate| {
                    let local_costs = self.local_costs(request, candidate)?;
                    let local_total = sum_weighted_costs(&local_costs)?;
                    let tie_values = self.tie_values(request, candidate)?;
                    Ok((candidate.clone(), local_costs, local_total, tie_values))
                })
                .collect::<Result<Vec<_>, RealizationError>>()?;
            rows.sort_by(|left, right| {
                (
                    left.2,
                    left.3.as_slice(),
                    left.0.concrete().id(),
                    left.0.correspondence().id(),
                )
                    .cmp(&(
                        right.2,
                        right.3.as_slice(),
                        right.0.concrete().id(),
                        right.0.correspondence().id(),
                    ))
            });
            ranked_candidates.extend(rows.into_iter().enumerate().map(
                |(rank, (candidate, local_costs, local_total, _))| RankedCandidateEvidence {
                    position,
                    request_id: request.id(),
                    rank: rank + 1,
                    candidate,
                    local_costs,
                    local_total,
                },
            ));
        }
        let selected = best
            .chosen_indices
            .iter()
            .enumerate()
            .map(|(position, index)| SelectedCandidate {
                id: selection_id(
                    requests[position].id(),
                    feasible_layers[position][*index].concrete.id(),
                    feasible_layers[position][*index].correspondence.id(),
                ),
                request_id: requests[position].id(),
                candidate: feasible_layers[position][*index].clone(),
                local_costs: best.local_costs[position].clone(),
            })
            .collect::<Vec<_>>();
        let derivation = selected
            .iter()
            .enumerate()
            .map(|(position, selected)| SelectionDerivation {
                position,
                request_id: selected.request_id,
                generator: selected.candidate.generator.clone(),
                concrete_diagram_id: selected.candidate.concrete.id(),
                abstract_correspondence_id: selected.candidate.correspondence.id(),
                incoming_correspondence_id: position
                    .checked_sub(1)
                    .map(|index| best.chosen_transitions[index].correspondence.id()),
            })
            .collect();
        let named_costs = best
            .named_totals
            .into_iter()
            .map(|(policy, (unweighted, weight))| NamedCost::new(policy, unweighted, weight))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(RealizationSearchResult {
            selected,
            ranked_candidates,
            transitions: best.chosen_transitions,
            derivation,
            total_cost: best.total,
            named_costs,
            rejected_candidates: rejected,
            summary,
            tie_break_diagnostics,
        })
    }

    fn initial_states(
        &self,
        request: &RealizationRequest,
        candidates: &[GeneratedCandidate],
    ) -> Result<Vec<PathState>, RealizationError> {
        candidates
            .iter()
            .enumerate()
            .map(|(candidate_index, candidate)| {
                let local = self.local_costs(request, candidate)?;
                let mut state = PathState {
                    candidate_index,
                    chosen_indices: vec![candidate_index],
                    chosen_transitions: Vec::new(),
                    local_costs: vec![local.clone()],
                    named_totals: BTreeMap::new(),
                    total: ExactCost::zero(),
                    tie_values: self.tie_values(request, candidate)?,
                    seed_key: mix_seed(0, request.seed_path().root_seed(), candidate.concrete.id()),
                };
                accumulate_named(&mut state, &local)?;
                Ok(state)
            })
            .collect()
    }

    fn local_costs(
        &self,
        request: &RealizationRequest,
        candidate: &GeneratedCandidate,
    ) -> Result<Vec<NamedCost>, RealizationError> {
        request
            .policy()
            .soft_terms()
            .iter()
            .map(|term| {
                let evaluator = self.soft_evaluator(term.kind())?;
                NamedCost::new(
                    term.kind().clone(),
                    evaluator.local_cost(request, term, candidate)?,
                    term.weight(),
                )
            })
            .collect()
    }

    fn transition_costs(
        &self,
        request: &RealizationRequest,
        preceding: &GeneratedCandidate,
        candidate: &GeneratedCandidate,
        transition: &CandidateTransition,
    ) -> Result<Vec<NamedCost>, RealizationError> {
        request
            .policy()
            .soft_terms()
            .iter()
            .map(|term| {
                let evaluator = self.soft_evaluator(term.kind())?;
                NamedCost::new(
                    term.kind().clone(),
                    evaluator.transition_cost(request, term, preceding, candidate, transition)?,
                    term.weight(),
                )
            })
            .collect()
    }

    fn tie_values(
        &self,
        request: &RealizationRequest,
        candidate: &GeneratedCandidate,
    ) -> Result<Vec<ExactQuantity>, RealizationError> {
        request
            .policy()
            .tie_break_order()
            .iter()
            .map(|kind| {
                let term = request
                    .policy()
                    .soft_terms()
                    .iter()
                    .find(|term| term.kind() == kind)
                    .ok_or_else(|| RealizationError::MissingSoftEvaluator { kind: kind.clone() })?;
                self.soft_evaluator(kind)?
                    .tie_break_value(request, term, candidate)
            })
            .collect()
    }

    fn soft_evaluator(
        &self,
        kind: &SoftPolicyKind,
    ) -> Result<&Arc<dyn SoftPolicyEvaluator>, RealizationError> {
        self.soft_policies
            .evaluators
            .get(kind)
            .ok_or_else(|| RealizationError::MissingSoftEvaluator { kind: kind.clone() })
    }
}

fn sum_weighted_costs(costs: &[NamedCost]) -> Result<ExactCost, RealizationError> {
    costs.iter().try_fold(ExactCost::zero(), |total, cost| {
        total.checked_add(cost.weighted())
    })
}

fn selection_id(
    request_id: RealizationId,
    concrete: DiagramId,
    correspondence: CorrespondenceId,
) -> RealizationId {
    let mut canonical = CanonicalBytes::new();
    canonical.push_id("concrete", concrete.semantic_id());
    canonical.push_id("correspondence", correspondence.semantic_id());
    RealizationId::from_parent(request_id, &canonical)
}

fn capability_violations(
    request: &RealizationRequest,
    candidate: &GeneratedCandidate,
) -> Result<Vec<ConstraintViolation>, RealizationError> {
    let kind = HardConstraintKind::new("instrument.capability")
        .expect("stable built-in hard constraint name");
    candidate
        .instrument_demands()
        .iter()
        .filter_map(|demand| {
            request
                .capabilities()
                .validate_instrument_demand(demand.profile(), demand.demand())
                .err()
                .map(|error| {
                    let evidence = payload_text("capability_error", &error.to_string())?;
                    ConstraintViolation::new(kind.clone(), demand.entities().to_vec(), evidence)
                })
        })
        .collect()
}

fn accumulate_named(state: &mut PathState, costs: &[NamedCost]) -> Result<(), RealizationError> {
    for cost in costs {
        state.total = state.total.checked_add(cost.weighted)?;
        let entry = state
            .named_totals
            .entry(cost.policy.clone())
            .or_insert((ExactCost::zero(), cost.weight));
        if entry.1 != cost.weight {
            return Err(RealizationError::PolicyWeightChangedWithinProgression {
                kind: cost.policy.clone(),
            });
        }
        entry.0 = entry.0.checked_add(cost.unweighted)?;
    }
    Ok(())
}

fn add_vectors(
    left: &[ExactQuantity],
    right: &[ExactQuantity],
) -> Result<Vec<ExactQuantity>, RealizationError> {
    if left.len() != right.len() {
        return Err(RealizationError::TieBreakShapeChanged);
    }
    left.iter()
        .zip(right)
        .map(|(left, right)| left.checked_add(*right))
        .collect()
}

fn compare_states(left: &PathState, right: &PathState) -> Ordering {
    left.total
        .cmp(&right.total)
        .then_with(|| left.tie_values.cmp(&right.tie_values))
        .then_with(|| left.seed_key.cmp(&right.seed_key))
        .then_with(|| left.chosen_indices.cmp(&right.chosen_indices))
}

fn mix_seed(previous: u64, root: u64, diagram: DiagramId) -> u64 {
    diagram
        .to_string()
        .bytes()
        .fold(previous ^ root ^ 0xcbf2_9ce4_8422_2325, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
        })
}

fn tie_diagnostics(
    best: &PathState,
    states: &[PathState],
    request: &RealizationRequest,
) -> Result<Vec<TieBreakDiagnostic>, RealizationError> {
    let Some(compared) = states
        .iter()
        .skip(1)
        .find(|state| state.total == best.total)
    else {
        return Ok(Vec::new());
    };
    let rule = request
        .policy()
        .tie_break_order()
        .iter()
        .zip(best.tie_values.iter().zip(&compared.tie_values))
        .find_map(|(kind, (left, right))| (left != right).then(|| kind.clone()))
        .unwrap_or_else(|| SoftPolicyKind::new("deterministic.seed").expect("stable literal"));
    Ok(vec![TieBreakDiagnostic::new(
        rule,
        payload_text("candidate_path", &format!("{:?}", compared.chosen_indices))?,
        payload_text("selected_path", &format!("{:?}", best.chosen_indices))?,
    )])
}

fn payload_text(key: &str, text: &str) -> Result<ExtensionPayload, RealizationError> {
    Ok(ExtensionPayload::from_fields([extension_field(
        key,
        ExtensionValue::Text(ExtensionText::new(text)?),
    )?])?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_path_algebra_keeps_hard_infeasibility_distinct() {
        let algebra = ExactPathAlgebra;
        let half = ExactPathWeight::reachable(vec![ExactQuantity::new(1, 2).unwrap()]);
        let third = ExactPathWeight::reachable(vec![ExactQuantity::new(1, 3).unwrap()]);
        assert_eq!(algebra.alternative(&half, &third), third);
        assert_eq!(
            algebra.sequential(&half, &ExactPathWeight::Unreachable),
            ExactPathWeight::Unreachable
        );
    }

    #[test]
    fn exact_path_algebra_is_distributive_on_bounded_rational_evidence() {
        let algebra = ExactPathAlgebra;
        let values = [
            ExactPathWeight::Unreachable,
            ExactPathWeight::Reachable(Vec::new()),
            ExactPathWeight::reachable(vec![ExactQuantity::new(1, 3).unwrap()]),
            ExactPathWeight::reachable(vec![ExactQuantity::new(1, 2).unwrap()]),
            ExactPathWeight::reachable(vec![
                ExactQuantity::new(1, 3).unwrap(),
                ExactQuantity::new(1, 6).unwrap(),
            ]),
        ];
        for left in &values {
            for middle in &values {
                for right in &values {
                    assert_eq!(
                        algebra.sequential(left, &algebra.alternative(middle, right)),
                        algebra.alternative(
                            &algebra.sequential(left, middle),
                            &algebra.sequential(left, right),
                        )
                    );
                    assert_eq!(
                        algebra.sequential(&algebra.alternative(left, middle), right),
                        algebra.alternative(
                            &algebra.sequential(left, right),
                            &algebra.sequential(middle, right),
                        )
                    );
                }
            }
        }
    }
}
