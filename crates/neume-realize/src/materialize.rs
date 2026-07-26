//! The sole structural-to-backend event materialization boundary.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use neume_core::{CanonicalBytes, Event, Pattern, Ticks};
use neume_structure::{
    CorrespondenceId, DerivationNodeId, EntityId, ExtensionKey, ExtensionPayload, RealizationId,
    TransformStepId,
};
use serde::{Deserialize, Serialize};

use crate::{MaterializerName, RealizationResult};

/// One exact control value at an absolute tick.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ControlPoint {
    tick: Ticks,
    value: ExtensionPayload,
}

impl ControlPoint {
    /// Construct a theory-owned exact control value.
    #[must_use]
    pub const fn new(tick: Ticks, value: ExtensionPayload) -> Self {
        Self { tick, value }
    }

    /// Return absolute tick.
    #[must_use]
    pub const fn tick(&self) -> Ticks {
        self.tick
    }

    /// Return typed theory-owned value.
    #[must_use]
    pub const fn value(&self) -> &ExtensionPayload {
        &self.value
    }
}

/// Backend-neutral continuous or piecewise control signal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "ControlSignalWire", into = "ControlSignalWire")]
pub struct ControlSignal {
    control: ExtensionKey,
    points: Vec<ControlPoint>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct ControlSignalWire {
    control: ExtensionKey,
    points: Vec<ControlPoint>,
}

impl ControlSignal {
    /// Construct a non-empty signal with strictly increasing ticks.
    ///
    /// # Errors
    ///
    /// Returns [`MaterializationError::EmptyControlSignal`] for no points or
    /// [`MaterializationError::NonMonotoneControlSignal`] when ticks repeat or
    /// decrease.
    pub fn new(
        control: ExtensionKey,
        points: impl Into<Vec<ControlPoint>>,
    ) -> Result<Self, MaterializationError> {
        let points = points.into();
        if points.is_empty() {
            return Err(MaterializationError::EmptyControlSignal);
        }
        if points.windows(2).any(|pair| pair[0].tick >= pair[1].tick) {
            return Err(MaterializationError::NonMonotoneControlSignal);
        }
        Ok(Self { control, points })
    }

    /// Return package-defined control name.
    #[must_use]
    pub const fn control(&self) -> &ExtensionKey {
        &self.control
    }

    /// Return ordered exact points.
    #[must_use]
    pub fn points(&self) -> &[ControlPoint] {
        &self.points
    }
}

impl From<ControlSignal> for ControlSignalWire {
    fn from(value: ControlSignal) -> Self {
        Self {
            control: value.control,
            points: value.points,
        }
    }
}

impl TryFrom<ControlSignalWire> for ControlSignal {
    type Error = MaterializationError;

    fn try_from(value: ControlSignalWire) -> Result<Self, Self::Error> {
        Self::new(value.control, value.points)
    }
}

/// Stable reference to one materialized output.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "index", rename_all = "snake_case")]
pub enum OutputReference {
    /// Index into [`MaterializationPlan::pattern`].
    Event(usize),
    /// Index into [`MaterializationPlan::controls`].
    Control(usize),
}

/// Complete structural origin for one event or control.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutputProvenance {
    output: OutputReference,
    output_fingerprint: ExtensionPayload,
    abstract_entities: Vec<EntityId>,
    concrete_entity: EntityId,
    transform_step_id: TransformStepId,
    correspondence_id: CorrespondenceId,
    derivation_node_id: DerivationNodeId,
    request_id: RealizationId,
    result_id: RealizationId,
    decisions: ExtensionPayload,
}

impl OutputProvenance {
    /// Build exact output provenance from a validated realization trace.
    ///
    /// # Errors
    ///
    /// Returns [`MaterializationError::MissingConcreteTrace`] if
    /// `concrete_entity` is not traced by `result`.
    pub fn from_result(
        result: &RealizationResult,
        output: OutputReference,
        concrete_entity: EntityId,
        output_fingerprint: ExtensionPayload,
        decisions: ExtensionPayload,
    ) -> Result<Self, MaterializationError> {
        let trace = result
            .traces()
            .iter()
            .find(|trace| trace.concrete_entity_id() == concrete_entity)
            .ok_or(MaterializationError::MissingConcreteTrace { concrete_entity })?;
        Ok(Self {
            output,
            output_fingerprint,
            abstract_entities: trace.abstract_sources().to_vec(),
            concrete_entity,
            transform_step_id: trace.transform_step_id(),
            correspondence_id: trace.correspondence_id(),
            derivation_node_id: trace.derivation_node_id(),
            request_id: result.request_id(),
            result_id: result.id(),
            decisions,
        })
    }

    /// Return the output covered by this evidence.
    #[must_use]
    pub const fn output(&self) -> OutputReference {
        self.output
    }

    /// Return the materializer's exact canonical encoding of this output.
    ///
    /// Materializers must include every backend event field that can affect
    /// rendering. This keeps plan identities collision-free even though
    /// [`Event`] deliberately does not prescribe a universal event payload.
    #[must_use]
    pub const fn output_fingerprint(&self) -> &ExtensionPayload {
        &self.output_fingerprint
    }

    /// Return abstract origins.
    #[must_use]
    pub fn abstract_entities(&self) -> &[EntityId] {
        &self.abstract_entities
    }

    /// Return concrete realized entity.
    #[must_use]
    pub const fn concrete_entity(&self) -> EntityId {
        self.concrete_entity
    }

    /// Return transform trace identity.
    #[must_use]
    pub const fn transform_step_id(&self) -> TransformStepId {
        self.transform_step_id
    }

    /// Return correspondence identity.
    #[must_use]
    pub const fn correspondence_id(&self) -> CorrespondenceId {
        self.correspondence_id
    }

    /// Return derivation-node identity.
    #[must_use]
    pub const fn derivation_node_id(&self) -> DerivationNodeId {
        self.derivation_node_id
    }

    /// Return realization request identity.
    #[must_use]
    pub const fn request_id(&self) -> RealizationId {
        self.request_id
    }

    /// Return validated realization result identity.
    #[must_use]
    pub const fn result_id(&self) -> RealizationId {
        self.result_id
    }

    /// Return materializer-specific control/signal decisions.
    #[must_use]
    pub const fn decisions(&self) -> &ExtensionPayload {
        &self.decisions
    }
}

/// Unvalidated output of one registered materializer.
#[derive(Clone, Debug)]
pub struct MaterializationDraft<E: Event> {
    /// Backend events.
    pub pattern: Pattern<E>,
    /// Backend-neutral continuous controls.
    pub controls: Vec<ControlSignal>,
    /// Structural side table, exactly one row per event/control.
    pub provenance: Vec<OutputProvenance>,
}

/// Validated immutable plan consumed by every rendering surface.
#[derive(Clone, Debug)]
pub struct MaterializationPlan<E: Event> {
    id: RealizationId,
    realization: Arc<RealizationResult>,
    pattern: Pattern<E>,
    controls: Vec<ControlSignal>,
    provenance: Vec<OutputProvenance>,
}

impl<E: Event> MaterializationPlan<E> {
    /// Validate a materializer draft against its realization result.
    ///
    /// # Errors
    ///
    /// Returns a [`MaterializationError`] when any output is untraced,
    /// uncovered, multiply covered, outside the plan, or belongs to a
    /// different realization result.
    pub fn new(
        result: &RealizationResult,
        draft: MaterializationDraft<E>,
    ) -> Result<Self, MaterializationError> {
        validate_provenance(result, &draft)?;
        let id = derive_plan_id(result.id(), &draft)?;
        Ok(Self {
            id,
            realization: Arc::new(result.clone()),
            pattern: draft.pattern,
            controls: draft.controls,
            provenance: draft.provenance,
        })
    }

    /// Return stable plan identity.
    #[must_use]
    pub const fn id(&self) -> RealizationId {
        self.id
    }

    /// Return source realization result.
    #[must_use]
    pub fn realization_result_id(&self) -> RealizationId {
        self.realization.id()
    }

    /// Return the selected realization that this plan materializes.
    ///
    /// Inspection, playback, rendering, and export all consume this same
    /// immutable evidence object. No downstream surface needs to reconstruct
    /// musical reasoning from emitted events.
    #[must_use]
    pub fn realization(&self) -> &RealizationResult {
        self.realization.as_ref()
    }

    /// Clone the selected realization handle without duplicating its evidence.
    #[must_use]
    pub fn shared_realization(&self) -> Arc<RealizationResult> {
        Arc::clone(&self.realization)
    }

    /// Return immutable generic event pattern.
    #[must_use]
    pub const fn pattern(&self) -> &Pattern<E> {
        &self.pattern
    }

    /// Return continuous-control outputs.
    #[must_use]
    pub fn controls(&self) -> &[ControlSignal] {
        &self.controls
    }

    /// Return stable structural side table.
    #[must_use]
    pub fn provenance(&self) -> &[OutputProvenance] {
        &self.provenance
    }

    /// Return the same immutable plan for every downstream use.
    #[must_use]
    pub const fn for_use(&self, _usage: MaterializationUse) -> &Self {
        self
    }
}

/// Downstream consumer that must use the shared immutable plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MaterializationUse {
    /// Interactive playback.
    Playback,
    /// Offline audio/control rendering.
    OfflineRender,
    /// External event export.
    Export,
    /// Structural UI highlighting.
    Highlighting,
    /// Composition history, diff, and blame.
    History,
}

/// Registered theory/model-specific materialization implementation.
pub trait Materializer<E: Event>: Send + Sync {
    /// Stable registry name.
    fn name(&self) -> &MaterializerName;

    /// Convert only a validated concrete result into a draft.
    ///
    /// # Errors
    ///
    /// Returns [`MaterializationError`] when theory-specific event or control
    /// construction cannot be completed.
    fn materialize(
        &self,
        result: &RealizationResult,
    ) -> Result<MaterializationDraft<E>, MaterializationError>;
}

/// Registry and sole invocation boundary for materializers of one event type.
#[derive(Default)]
pub struct MaterializationRegistry<E: Event> {
    materializers: BTreeMap<MaterializerName, Arc<dyn Materializer<E>>>,
}

impl<E: Event> MaterializationRegistry<E> {
    /// Construct an empty registry.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            materializers: BTreeMap::new(),
        }
    }

    /// Register one uniquely named materializer.
    ///
    /// # Errors
    ///
    /// Returns [`MaterializationError::DuplicateMaterializer`] when the stable
    /// name is already present.
    pub fn register(
        &mut self,
        materializer: impl Materializer<E> + 'static,
    ) -> Result<(), MaterializationError> {
        let name = materializer.name().clone();
        if self
            .materializers
            .insert(name.clone(), Arc::new(materializer))
            .is_some()
        {
            return Err(MaterializationError::DuplicateMaterializer { name });
        }
        Ok(())
    }

    /// Invoke the registered boundary and validate its complete side table.
    ///
    /// # Errors
    ///
    /// Returns [`MaterializationError::UnknownMaterializer`] for an absent
    /// name, or any validation error produced by the materializer draft.
    pub fn materialize(
        &self,
        name: &MaterializerName,
        result: &RealizationResult,
    ) -> Result<MaterializationPlan<E>, MaterializationError> {
        let materializer = self
            .materializers
            .get(name)
            .ok_or_else(|| MaterializationError::UnknownMaterializer { name: name.clone() })?;
        MaterializationPlan::new(result, materializer.materialize(result)?)
    }
}

/// Invalid materialization registration, signal, or provenance.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum MaterializationError {
    /// Registered name repeated.
    #[error("materializer `{name:?}` is already registered")]
    DuplicateMaterializer {
        /// Duplicate name.
        name: MaterializerName,
    },
    /// Requested materializer is absent.
    #[error("materializer `{name:?}` is not registered")]
    UnknownMaterializer {
        /// Missing name.
        name: MaterializerName,
    },
    /// Continuous signal had no values.
    #[error("control signal must contain at least one point")]
    EmptyControlSignal,
    /// Continuous signal ticks were not strictly increasing.
    #[error("control signal points must have strictly increasing ticks")]
    NonMonotoneControlSignal,
    /// One output had no provenance.
    #[error("materialized output {output:?} has no provenance")]
    MissingProvenance {
        /// Uncovered output.
        output: OutputReference,
    },
    /// One output had multiple provenance rows.
    #[error("materialized output {output:?} has duplicate provenance")]
    DuplicateProvenance {
        /// Duplicate output.
        output: OutputReference,
    },
    /// Side table referenced an absent output.
    #[error("provenance references absent output {output:?}")]
    OutputOutsidePlan {
        /// Invalid reference.
        output: OutputReference,
    },
    /// Concrete entity had no validated realization trace.
    #[error("concrete entity {concrete_entity} has no realization trace")]
    MissingConcreteTrace {
        /// Untraced concrete entity.
        concrete_entity: EntityId,
    },
    /// Provenance does not belong to the supplied result.
    #[error("output provenance does not match validated realization result")]
    ProvenanceResultMismatch,
    /// An event could not be encoded into canonical identity bytes.
    #[error("event payload could not be encoded canonically: {0}")]
    EventEncoding(String),
}

fn validate_provenance<E: Event>(
    result: &RealizationResult,
    draft: &MaterializationDraft<E>,
) -> Result<(), MaterializationError> {
    let mut seen = BTreeSet::new();
    for provenance in &draft.provenance {
        let output = provenance.output;
        let exists = match output {
            OutputReference::Event(index) => index < draft.pattern.len(),
            OutputReference::Control(index) => index < draft.controls.len(),
        };
        if !exists {
            return Err(MaterializationError::OutputOutsidePlan { output });
        }
        if !seen.insert(output) {
            return Err(MaterializationError::DuplicateProvenance { output });
        }
        let trace = result
            .traces()
            .iter()
            .find(|trace| trace.concrete_entity_id() == provenance.concrete_entity)
            .ok_or(MaterializationError::MissingConcreteTrace {
                concrete_entity: provenance.concrete_entity,
            })?;
        if provenance.result_id != result.id()
            || provenance.request_id != result.request_id()
            || provenance.correspondence_id != result.correspondence().id()
            || provenance.abstract_entities != trace.abstract_sources()
            || provenance.transform_step_id != trace.transform_step_id()
            || provenance.derivation_node_id != trace.derivation_node_id()
        {
            return Err(MaterializationError::ProvenanceResultMismatch);
        }
    }
    for index in 0..draft.pattern.len() {
        let output = OutputReference::Event(index);
        if !seen.contains(&output) {
            return Err(MaterializationError::MissingProvenance { output });
        }
    }
    for index in 0..draft.controls.len() {
        let output = OutputReference::Control(index);
        if !seen.contains(&output) {
            return Err(MaterializationError::MissingProvenance { output });
        }
    }
    Ok(())
}

fn derive_plan_id<E: Event>(
    result_id: RealizationId,
    draft: &MaterializationDraft<E>,
) -> Result<RealizationId, MaterializationError> {
    let mut canonical = CanonicalBytes::new();
    canonical.push_str("event_sort", E::event_sort_name());
    canonical.push_str("pattern_name", &draft.pattern.name);
    for event in draft.pattern.events() {
        canonical.push_i64("event_start", event.start_tick());
        canonical.push_i64("event_duration", event.duration_ticks());
        canonical.push_bytes(
            "event_payload",
            &crate::materialization_persistence::canonical_json_bytes(event)
                .map_err(MaterializationError::EventEncoding)?,
        );
    }
    for control in &draft.controls {
        canonical.push_str("control", control.control.as_str());
        for point in &control.points {
            canonical.push_i64("control_tick", point.tick);
            canonical.push_bytes("control_value", &point.value.canonical_bytes());
        }
    }
    for provenance in &draft.provenance {
        match provenance.output {
            OutputReference::Event(index) => {
                canonical.push_str("output_kind", "event");
                canonical.push_u64("output_index", index as u64);
            }
            OutputReference::Control(index) => {
                canonical.push_str("output_kind", "control");
                canonical.push_u64("output_index", index as u64);
            }
        }
        canonical.push_bytes(
            "output_fingerprint",
            &provenance.output_fingerprint.canonical_bytes(),
        );
        canonical.push_id("concrete_entity", provenance.concrete_entity.semantic_id());
        for entity in &provenance.abstract_entities {
            canonical.push_id("abstract_entity", entity.semantic_id());
        }
        canonical.push_id("transform_step", provenance.transform_step_id.semantic_id());
        canonical.push_id("correspondence", provenance.correspondence_id.semantic_id());
        canonical.push_id("derivation", provenance.derivation_node_id.semantic_id());
        canonical.push_bytes("decisions", &provenance.decisions.canonical_bytes());
    }
    Ok(RealizationId::from_parent(result_id, &canonical))
}
