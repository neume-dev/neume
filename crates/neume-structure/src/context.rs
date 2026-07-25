//! Explicit theory/model references and musical interpretation contexts.

use std::collections::BTreeSet;

use neume_core::{CanonicalBytes, SemanticId, Ticks};
use serde::{Deserialize, Serialize};

use crate::reference::{
    AnalysisFrameRef, PackageRef, ReferenceError, TheoryRef, validate_reference,
};
use crate::tuning::{
    EqualDivisionTuning, FrequencyTuning, NamedTuningRef, RatioTuning, TuningReference,
};
use crate::{ContextId, ModelId};

/// Optional, required, or incompatible context data.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldRequirement {
    /// The model does not require the field but permits a caller to supply it.
    #[default]
    Optional,
    /// The model cannot be interpreted without the field.
    Required,
    /// Supplying the field is incompatible with the model.
    Forbidden,
}

/// Optional context field named by a validation diagnostic.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContextField {
    /// Tuning reference.
    Tuning,
    /// Analysis frame.
    AnalysisFrame,
    /// Selected package.
    SelectedPackage,
}

/// Broad temporal carrier selected by a context.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TemporalMode {
    /// Recurring metrical numerator and beat unit.
    Meter,
    /// Pointed grouped cycle.
    Cycle,
    /// Unmetered or freely timed material.
    Free,
    /// Bounded or open live realization horizon.
    LiveHorizon,
}

/// Validated meter reference independent of a tick resolution.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "MeterContextWire", into = "MeterContextWire")]
pub struct MeterContext {
    beats_per_cycle: u32,
    beat_unit: u32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct MeterContextWire {
    beats_per_cycle: u32,
    beat_unit: u32,
}

impl MeterContext {
    /// Construct a meter with positive numerator and beat unit.
    ///
    /// # Errors
    ///
    /// Returns [`ContextError::InvalidMeter`] when either value is zero.
    pub fn new(beats_per_cycle: u32, beat_unit: u32) -> Result<Self, ContextError> {
        if beats_per_cycle == 0 || beat_unit == 0 {
            return Err(ContextError::InvalidMeter {
                beats_per_cycle,
                beat_unit,
            });
        }
        Ok(Self {
            beats_per_cycle,
            beat_unit,
        })
    }

    /// Return the number of beats in one metrical cycle.
    #[must_use]
    pub const fn beats_per_cycle(self) -> u32 {
        self.beats_per_cycle
    }

    /// Return the reciprocal beat unit.
    #[must_use]
    pub const fn beat_unit(self) -> u32 {
        self.beat_unit
    }
}

impl From<MeterContext> for MeterContextWire {
    fn from(value: MeterContext) -> Self {
        Self {
            beats_per_cycle: value.beats_per_cycle,
            beat_unit: value.beat_unit,
        }
    }
}

impl TryFrom<MeterContextWire> for MeterContext {
    type Error = ContextError;

    fn try_from(value: MeterContextWire) -> Result<Self, Self::Error> {
        Self::new(value.beats_per_cycle, value.beat_unit)
    }
}

/// Validated pointed grouping of a finite cycle.
///
/// Groups are counted in abstract pulses. Conversion into concrete ticks is a
/// later realization concern.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "CycleContextWire", into = "CycleContextWire")]
pub struct CycleContext {
    groups: Vec<u32>,
    anchor: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct CycleContextWire {
    groups: Vec<u32>,
    anchor: u32,
}

impl CycleContext {
    /// Construct a positive grouped cycle and validate its anchor.
    ///
    /// # Errors
    ///
    /// Returns a typed cycle error for empty/zero groups, overflow, or an
    /// out-of-range anchor.
    pub fn new(groups: impl Into<Vec<u32>>, anchor: u32) -> Result<Self, ContextError> {
        let groups = groups.into();
        if groups.is_empty() {
            return Err(ContextError::EmptyCycle);
        }
        if let Some(index) = groups.iter().position(|group| *group == 0) {
            return Err(ContextError::ZeroCycleGroup { index });
        }
        let pulses = groups
            .iter()
            .try_fold(0_u32, |sum, group| sum.checked_add(*group))
            .ok_or(ContextError::CycleOverflow)?;
        if anchor >= pulses {
            return Err(ContextError::CycleAnchorOutOfRange { anchor, pulses });
        }
        Ok(Self { groups, anchor })
    }

    /// Return the ordered pulse groups.
    #[must_use]
    pub fn groups(&self) -> &[u32] {
        &self.groups
    }

    /// Return the pointed pulse phase.
    #[must_use]
    pub const fn anchor(&self) -> u32 {
        self.anchor
    }

    /// Return the total pulses in one cycle.
    #[must_use]
    pub fn pulse_count(&self) -> u32 {
        self.groups.iter().copied().sum()
    }
}

impl From<CycleContext> for CycleContextWire {
    fn from(value: CycleContext) -> Self {
        Self {
            groups: value.groups,
            anchor: value.anchor,
        }
    }
}

impl TryFrom<CycleContextWire> for CycleContext {
    type Error = ContextError;

    fn try_from(value: CycleContextWire) -> Result<Self, Self::Error> {
        Self::new(value.groups, value.anchor)
    }
}

/// A bounded or open live realization horizon.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "LiveHorizonWire", into = "LiveHorizonWire")]
pub struct LiveHorizon {
    starts_at: Ticks,
    known_until: Option<Ticks>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct LiveHorizonWire {
    starts_at: Ticks,
    known_until: Option<Ticks>,
}

impl LiveHorizon {
    /// Construct a live horizon.
    ///
    /// `None` for `known_until` represents an open future horizon.
    ///
    /// # Errors
    ///
    /// Returns [`ContextError::InvalidLiveHorizon`] when a finite end is not
    /// later than the start.
    pub fn new(starts_at: Ticks, known_until: Option<Ticks>) -> Result<Self, ContextError> {
        if known_until.is_some_and(|end| end <= starts_at) {
            return Err(ContextError::InvalidLiveHorizon {
                starts_at,
                known_until,
            });
        }
        Ok(Self {
            starts_at,
            known_until,
        })
    }

    /// Construct an open live horizon beginning at `starts_at`.
    #[must_use]
    pub const fn open(starts_at: Ticks) -> Self {
        Self {
            starts_at,
            known_until: None,
        }
    }

    /// Return the inclusive horizon start.
    #[must_use]
    pub const fn starts_at(self) -> Ticks {
        self.starts_at
    }

    /// Return the exclusive known end, or `None` for an open horizon.
    #[must_use]
    pub const fn known_until(self) -> Option<Ticks> {
        self.known_until
    }

    /// Return whether the horizon has no known future end.
    #[must_use]
    pub const fn is_open(self) -> bool {
        self.known_until.is_none()
    }
}

impl From<LiveHorizon> for LiveHorizonWire {
    fn from(value: LiveHorizon) -> Self {
        Self {
            starts_at: value.starts_at,
            known_until: value.known_until,
        }
    }
}

impl TryFrom<LiveHorizonWire> for LiveHorizon {
    type Error = ContextError;

    fn try_from(value: LiveHorizonWire) -> Result<Self, Self::Error> {
        Self::new(value.starts_at, value.known_until)
    }
}

/// Explicit temporal interpretation selected by a context.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TemporalContext {
    /// Recurring meter.
    Meter(MeterContext),
    /// Pointed grouped cycle.
    Cycle(CycleContext),
    /// Free or unmetered time.
    Free,
    /// Live realization horizon.
    LiveHorizon(LiveHorizon),
}

impl TemporalContext {
    /// Return the broad temporal carrier kind.
    #[must_use]
    pub const fn mode(&self) -> TemporalMode {
        match self {
            Self::Meter(_) => TemporalMode::Meter,
            Self::Cycle(_) => TemporalMode::Cycle,
            Self::Free => TemporalMode::Free,
            Self::LiveHorizon(_) => TemporalMode::LiveHorizon,
        }
    }
}

/// One immutable component of a deterministic random seed path.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum SeedPathSegment {
    /// Edit-stable semantic label.
    Name(String),
    /// Stable semantic identity of a draw site.
    SemanticId(SemanticId),
    /// Explicit iteration number within one semantically identified site.
    Iteration(u64),
}

/// Root seed plus semantic draw-site path.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "SeedPathWire", into = "SeedPathWire")]
pub struct DeterministicSeedPath {
    root: u64,
    segments: Vec<SeedPathSegment>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct SeedPathWire {
    root: u64,
    segments: Vec<SeedPathSegment>,
}

impl DeterministicSeedPath {
    /// Construct an empty semantic path at `root`.
    #[must_use]
    pub const fn root(root: u64) -> Self {
        Self {
            root,
            segments: Vec::new(),
        }
    }

    /// Append an edit-stable semantic name.
    ///
    /// # Errors
    ///
    /// Returns [`ReferenceError`] through [`ContextError`] for an invalid name.
    pub fn child_name(&self, name: impl Into<String>) -> Result<Self, ContextError> {
        let mut segments = self.segments.clone();
        segments.push(SeedPathSegment::Name(validate_reference(
            "seed path name",
            name,
        )?));
        Ok(Self {
            root: self.root,
            segments,
        })
    }

    /// Append a stable semantic draw-site identity.
    #[must_use]
    pub fn child_id(&self, id: SemanticId) -> Self {
        let mut segments = self.segments.clone();
        segments.push(SeedPathSegment::SemanticId(id));
        Self {
            root: self.root,
            segments,
        }
    }

    /// Append an explicit semantic iteration number.
    #[must_use]
    pub fn child_iteration(&self, iteration: u64) -> Self {
        let mut segments = self.segments.clone();
        segments.push(SeedPathSegment::Iteration(iteration));
        Self {
            root: self.root,
            segments,
        }
    }

    /// Return the root seed.
    #[must_use]
    pub const fn root_seed(&self) -> u64 {
        self.root
    }

    /// Return path segments in derivation order.
    #[must_use]
    pub fn segments(&self) -> &[SeedPathSegment] {
        &self.segments
    }
}

impl From<DeterministicSeedPath> for SeedPathWire {
    fn from(value: DeterministicSeedPath) -> Self {
        Self {
            root: value.root,
            segments: value.segments,
        }
    }
}

impl TryFrom<SeedPathWire> for DeterministicSeedPath {
    type Error = ContextError;

    fn try_from(value: SeedPathWire) -> Result<Self, Self::Error> {
        for segment in &value.segments {
            if let SeedPathSegment::Name(name) = segment {
                validate_reference("seed path name", name.clone())?;
            }
        }
        Ok(Self {
            root: value.root,
            segments: value.segments,
        })
    }
}

/// Stable name of an ensemble or instrument capability.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct CapabilityName(String);

impl CapabilityName {
    /// Construct a capability name.
    ///
    /// # Errors
    ///
    /// Returns [`ReferenceError`] through [`ContextError`] for invalid text.
    pub fn new(value: impl Into<String>) -> Result<Self, ContextError> {
        Ok(Self(validate_reference("capability name", value)?))
    }

    /// Return the persistent capability name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<CapabilityName> for String {
    fn from(value: CapabilityName) -> Self {
        value.0
    }
}

impl TryFrom<String> for CapabilityName {
    type Error = ContextError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

/// Capabilities available to a realization ensemble.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "EnsembleWire", into = "EnsembleWire")]
pub struct EnsembleCapabilities {
    capabilities: BTreeSet<CapabilityName>,
    max_simultaneous_entities: Option<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct EnsembleWire {
    capabilities: BTreeSet<CapabilityName>,
    max_simultaneous_entities: Option<u32>,
}

impl EnsembleCapabilities {
    /// Construct an empty, unbounded capability set.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            capabilities: BTreeSet::new(),
            max_simultaneous_entities: None,
        }
    }

    /// Add a named capability.
    #[must_use]
    pub fn with_capability(mut self, capability: CapabilityName) -> Self {
        self.capabilities.insert(capability);
        self
    }

    /// Set the maximum number of simultaneously realizable entities.
    ///
    /// # Errors
    ///
    /// Returns [`ContextError::ZeroPolyphony`] for zero.
    pub fn with_max_simultaneous_entities(mut self, maximum: u32) -> Result<Self, ContextError> {
        if maximum == 0 {
            return Err(ContextError::ZeroPolyphony);
        }
        self.max_simultaneous_entities = Some(maximum);
        Ok(self)
    }

    /// Return whether the ensemble advertises `capability`.
    #[must_use]
    pub fn contains(&self, capability: &CapabilityName) -> bool {
        self.capabilities.contains(capability)
    }

    /// Iterate over capabilities in canonical order.
    pub fn iter(&self) -> impl Iterator<Item = &CapabilityName> {
        self.capabilities.iter()
    }

    /// Return the optional simultaneous-entity bound.
    #[must_use]
    pub const fn max_simultaneous_entities(&self) -> Option<u32> {
        self.max_simultaneous_entities
    }
}

impl From<EnsembleCapabilities> for EnsembleWire {
    fn from(value: EnsembleCapabilities) -> Self {
        Self {
            capabilities: value.capabilities,
            max_simultaneous_entities: value.max_simultaneous_entities,
        }
    }
}

impl TryFrom<EnsembleWire> for EnsembleCapabilities {
    type Error = ContextError;

    fn try_from(value: EnsembleWire) -> Result<Self, Self::Error> {
        if value.max_simultaneous_entities == Some(0) {
            return Err(ContextError::ZeroPolyphony);
        }
        Ok(Self {
            capabilities: value.capabilities,
            max_simultaneous_entities: value.max_simultaneous_entities,
        })
    }
}

/// Context fields and capabilities required or rejected by a model.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "RequirementsWire", into = "RequirementsWire")]
pub struct ModelContextRequirements {
    tuning: FieldRequirement,
    analysis_frame: FieldRequirement,
    selected_package: FieldRequirement,
    supported_temporal_modes: BTreeSet<TemporalMode>,
    required_capabilities: BTreeSet<CapabilityName>,
    forbidden_capabilities: BTreeSet<CapabilityName>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct RequirementsWire {
    tuning: FieldRequirement,
    analysis_frame: FieldRequirement,
    selected_package: FieldRequirement,
    supported_temporal_modes: BTreeSet<TemporalMode>,
    required_capabilities: BTreeSet<CapabilityName>,
    forbidden_capabilities: BTreeSet<CapabilityName>,
}

impl ModelContextRequirements {
    /// Construct permissive requirements: all optional fields, every temporal
    /// mode, and no required ensemble capability.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            tuning: FieldRequirement::Optional,
            analysis_frame: FieldRequirement::Optional,
            selected_package: FieldRequirement::Optional,
            supported_temporal_modes: BTreeSet::new(),
            required_capabilities: BTreeSet::new(),
            forbidden_capabilities: BTreeSet::new(),
        }
    }

    /// Set the model's tuning requirement.
    #[must_use]
    pub const fn with_tuning(mut self, requirement: FieldRequirement) -> Self {
        self.tuning = requirement;
        self
    }

    /// Set the model's analysis-frame requirement.
    #[must_use]
    pub const fn with_analysis_frame(mut self, requirement: FieldRequirement) -> Self {
        self.analysis_frame = requirement;
        self
    }

    /// Set the model's selected-package requirement.
    #[must_use]
    pub const fn with_selected_package(mut self, requirement: FieldRequirement) -> Self {
        self.selected_package = requirement;
        self
    }

    /// Restrict the accepted temporal carriers.
    ///
    /// An empty iterator restores the permissive “all temporal modes” state.
    #[must_use]
    pub fn with_temporal_modes(mut self, modes: impl IntoIterator<Item = TemporalMode>) -> Self {
        self.supported_temporal_modes = modes.into_iter().collect();
        self.normalize_temporal_modes();
        self
    }

    /// Require one ensemble capability.
    ///
    /// # Errors
    ///
    /// Returns [`ContextError::CapabilityRequirementConflict`] when the same
    /// capability is already forbidden.
    pub fn require_capability(mut self, capability: CapabilityName) -> Result<Self, ContextError> {
        if self.forbidden_capabilities.contains(&capability) {
            return Err(ContextError::CapabilityRequirementConflict { capability });
        }
        self.required_capabilities.insert(capability);
        Ok(self)
    }

    /// Forbid one ensemble capability.
    ///
    /// # Errors
    ///
    /// Returns [`ContextError::CapabilityRequirementConflict`] when the same
    /// capability is already required.
    pub fn forbid_capability(mut self, capability: CapabilityName) -> Result<Self, ContextError> {
        if self.required_capabilities.contains(&capability) {
            return Err(ContextError::CapabilityRequirementConflict { capability });
        }
        self.forbidden_capabilities.insert(capability);
        Ok(self)
    }

    /// Return the tuning requirement.
    #[must_use]
    pub const fn tuning(&self) -> FieldRequirement {
        self.tuning
    }

    /// Return the analysis-frame requirement.
    #[must_use]
    pub const fn analysis_frame(&self) -> FieldRequirement {
        self.analysis_frame
    }

    /// Return the selected-package requirement.
    #[must_use]
    pub const fn selected_package(&self) -> FieldRequirement {
        self.selected_package
    }

    /// Return supported temporal modes; empty means all modes.
    #[must_use]
    pub fn supported_temporal_modes(&self) -> &BTreeSet<TemporalMode> {
        &self.supported_temporal_modes
    }

    /// Return required ensemble capabilities.
    #[must_use]
    pub fn required_capabilities(&self) -> &BTreeSet<CapabilityName> {
        &self.required_capabilities
    }

    /// Return forbidden ensemble capabilities.
    #[must_use]
    pub fn forbidden_capabilities(&self) -> &BTreeSet<CapabilityName> {
        &self.forbidden_capabilities
    }

    /// Conservatively combine requirements for a composite operation.
    ///
    /// Required and forbidden fields dominate optional fields, but conflict
    /// with each other. Empty temporal sets mean universal support; otherwise
    /// supported modes intersect. Capability requirements and prohibitions
    /// are unioned and checked for conflict.
    pub fn combine_for_composite(&self, other: &Self) -> Result<Self, ContextError> {
        let tuning = combine_field(ContextField::Tuning, self.tuning, other.tuning)?;
        let analysis_frame = combine_field(
            ContextField::AnalysisFrame,
            self.analysis_frame,
            other.analysis_frame,
        )?;
        let selected_package = combine_field(
            ContextField::SelectedPackage,
            self.selected_package,
            other.selected_package,
        )?;
        let supported_temporal_modes = match (
            self.supported_temporal_modes.is_empty(),
            other.supported_temporal_modes.is_empty(),
        ) {
            (true, true) => BTreeSet::new(),
            (true, false) => other.supported_temporal_modes.clone(),
            (false, true) => self.supported_temporal_modes.clone(),
            (false, false) => self
                .supported_temporal_modes
                .intersection(&other.supported_temporal_modes)
                .copied()
                .collect(),
        };
        if !self.supported_temporal_modes.is_empty()
            && !other.supported_temporal_modes.is_empty()
            && supported_temporal_modes.is_empty()
        {
            return Err(ContextError::NoCommonTemporalMode);
        }
        let required_capabilities = self
            .required_capabilities
            .union(&other.required_capabilities)
            .cloned()
            .collect::<BTreeSet<_>>();
        let forbidden_capabilities = self
            .forbidden_capabilities
            .union(&other.forbidden_capabilities)
            .cloned()
            .collect::<BTreeSet<_>>();
        if let Some(capability) = required_capabilities
            .intersection(&forbidden_capabilities)
            .next()
        {
            return Err(ContextError::CapabilityRequirementConflict {
                capability: capability.clone(),
            });
        }
        Ok(Self {
            tuning,
            analysis_frame,
            selected_package,
            supported_temporal_modes,
            required_capabilities,
            forbidden_capabilities,
        })
    }

    fn validate(&self) -> Result<(), ContextError> {
        if let Some(capability) = self
            .required_capabilities
            .intersection(&self.forbidden_capabilities)
            .next()
        {
            return Err(ContextError::CapabilityRequirementConflict {
                capability: capability.clone(),
            });
        }
        Ok(())
    }

    fn normalize_temporal_modes(&mut self) {
        if self.supported_temporal_modes.len() == 4 {
            self.supported_temporal_modes.clear();
        }
    }
}

fn combine_field(
    field: ContextField,
    left: FieldRequirement,
    right: FieldRequirement,
) -> Result<FieldRequirement, ContextError> {
    match (left, right) {
        (FieldRequirement::Required, FieldRequirement::Forbidden)
        | (FieldRequirement::Forbidden, FieldRequirement::Required) => {
            Err(ContextError::CompositeFieldRequirementConflict { field })
        }
        (FieldRequirement::Required, _) | (_, FieldRequirement::Required) => {
            Ok(FieldRequirement::Required)
        }
        (FieldRequirement::Forbidden, _) | (_, FieldRequirement::Forbidden) => {
            Ok(FieldRequirement::Forbidden)
        }
        (FieldRequirement::Optional, FieldRequirement::Optional) => Ok(FieldRequirement::Optional),
    }
}

impl From<ModelContextRequirements> for RequirementsWire {
    fn from(value: ModelContextRequirements) -> Self {
        Self {
            tuning: value.tuning,
            analysis_frame: value.analysis_frame,
            selected_package: value.selected_package,
            supported_temporal_modes: value.supported_temporal_modes,
            required_capabilities: value.required_capabilities,
            forbidden_capabilities: value.forbidden_capabilities,
        }
    }
}

impl TryFrom<RequirementsWire> for ModelContextRequirements {
    type Error = ContextError;

    fn try_from(value: RequirementsWire) -> Result<Self, Self::Error> {
        let mut requirements = Self {
            tuning: value.tuning,
            analysis_frame: value.analysis_frame,
            selected_package: value.selected_package,
            supported_temporal_modes: value.supported_temporal_modes,
            required_capabilities: value.required_capabilities,
            forbidden_capabilities: value.forbidden_capabilities,
        };
        requirements.normalize_temporal_modes();
        requirements.validate()?;
        Ok(requirements)
    }
}

/// Stable reference to one concrete model of a theory.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "ModelRefWire", into = "ModelRefWire")]
pub struct ModelRef {
    id: ModelId,
    theory_id: crate::TheoryId,
    key: String,
    revision: String,
    requirements: ModelContextRequirements,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct ModelRefWire {
    id: ModelId,
    theory_id: crate::TheoryId,
    key: String,
    revision: String,
    requirements: ModelContextRequirements,
}

impl ModelRef {
    /// Construct a model reference under `theory`.
    ///
    /// Model requirements are part of model identity because changing the
    /// accepted context changes model semantics.
    ///
    /// # Errors
    ///
    /// Returns a typed reference or capability-requirement error.
    pub fn new(
        theory: &TheoryRef,
        key: impl Into<String>,
        revision: impl Into<String>,
        requirements: ModelContextRequirements,
    ) -> Result<Self, ContextError> {
        requirements.validate()?;
        let key = validate_reference("model key", key)?;
        let revision = validate_reference("model revision", revision)?;
        let id = derive_model_id(theory.id(), &key, &revision, &requirements);
        Ok(Self {
            id,
            theory_id: theory.id(),
            key,
            revision,
            requirements,
        })
    }

    /// Return the stable model identity.
    #[must_use]
    pub const fn id(&self) -> ModelId {
        self.id
    }

    /// Return the theory identity modeled by this reference.
    #[must_use]
    pub const fn theory_id(&self) -> crate::TheoryId {
        self.theory_id
    }

    /// Return the stable model key.
    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }

    /// Return the stable model revision.
    #[must_use]
    pub fn revision(&self) -> &str {
        &self.revision
    }

    /// Return the model's context requirements.
    #[must_use]
    pub const fn requirements(&self) -> &ModelContextRequirements {
        &self.requirements
    }
}

impl From<ModelRef> for ModelRefWire {
    fn from(value: ModelRef) -> Self {
        Self {
            id: value.id,
            theory_id: value.theory_id,
            key: value.key,
            revision: value.revision,
            requirements: value.requirements,
        }
    }
}

impl TryFrom<ModelRefWire> for ModelRef {
    type Error = ContextError;

    fn try_from(value: ModelRefWire) -> Result<Self, Self::Error> {
        value.requirements.validate()?;
        let key = validate_reference("model key", value.key)?;
        let revision = validate_reference("model revision", value.revision)?;
        let expected = derive_model_id(value.theory_id, &key, &revision, &value.requirements);
        if expected != value.id {
            return Err(ContextError::StoredIdentityMismatch { kind: "model" });
        }
        Ok(Self {
            id: expected,
            theory_id: value.theory_id,
            key,
            revision,
            requirements: value.requirements,
        })
    }
}

/// Explicit, validated context used to interpret structural music.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "MusicalContextWire", into = "MusicalContextWire")]
pub struct MusicalContext {
    id: ContextId,
    theory: TheoryRef,
    model: ModelRef,
    tuning: Option<TuningReference>,
    temporal: TemporalContext,
    ensemble: EnsembleCapabilities,
    analysis_frame: Option<AnalysisFrameRef>,
    selected_package: Option<PackageRef>,
    seed_path: DeterministicSeedPath,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct MusicalContextWire {
    id: ContextId,
    theory: TheoryRef,
    model: ModelRef,
    tuning: Option<TuningReference>,
    temporal: TemporalContext,
    ensemble: EnsembleCapabilities,
    analysis_frame: Option<AnalysisFrameRef>,
    selected_package: Option<PackageRef>,
    seed_path: DeterministicSeedPath,
}

impl MusicalContext {
    /// Start a validated context builder.
    #[must_use]
    pub fn builder(
        theory: TheoryRef,
        model: ModelRef,
        temporal: TemporalContext,
        seed_path: DeterministicSeedPath,
    ) -> MusicalContextBuilder {
        MusicalContextBuilder::new(theory, model, temporal, seed_path)
    }

    /// Return the stable context identity.
    #[must_use]
    pub const fn id(&self) -> ContextId {
        self.id
    }

    /// Return the selected theory.
    #[must_use]
    pub const fn theory(&self) -> &TheoryRef {
        &self.theory
    }

    /// Return the selected model.
    #[must_use]
    pub const fn model(&self) -> &ModelRef {
        &self.model
    }

    /// Return the optional tuning.
    #[must_use]
    pub const fn tuning(&self) -> Option<&TuningReference> {
        self.tuning.as_ref()
    }

    /// Return the temporal context.
    #[must_use]
    pub const fn temporal(&self) -> &TemporalContext {
        &self.temporal
    }

    /// Return ensemble capabilities.
    #[must_use]
    pub const fn ensemble(&self) -> &EnsembleCapabilities {
        &self.ensemble
    }

    /// Return the optional analysis frame.
    #[must_use]
    pub const fn analysis_frame(&self) -> Option<&AnalysisFrameRef> {
        self.analysis_frame.as_ref()
    }

    /// Return the optional selected package.
    #[must_use]
    pub const fn selected_package(&self) -> Option<&PackageRef> {
        self.selected_package.as_ref()
    }

    /// Return the deterministic seed path.
    #[must_use]
    pub const fn seed_path(&self) -> &DeterministicSeedPath {
        &self.seed_path
    }
}

impl From<MusicalContext> for MusicalContextWire {
    fn from(value: MusicalContext) -> Self {
        Self {
            id: value.id,
            theory: value.theory,
            model: value.model,
            tuning: value.tuning,
            temporal: value.temporal,
            ensemble: value.ensemble,
            analysis_frame: value.analysis_frame,
            selected_package: value.selected_package,
            seed_path: value.seed_path,
        }
    }
}

impl TryFrom<MusicalContextWire> for MusicalContext {
    type Error = ContextError;

    fn try_from(value: MusicalContextWire) -> Result<Self, Self::Error> {
        let context = MusicalContextBuilder {
            theory: value.theory,
            model: value.model,
            tuning: value.tuning,
            temporal: value.temporal,
            ensemble: value.ensemble,
            analysis_frame: value.analysis_frame,
            selected_package: value.selected_package,
            seed_path: value.seed_path,
        }
        .build()?;
        if context.id != value.id {
            return Err(ContextError::StoredIdentityMismatch { kind: "context" });
        }
        Ok(context)
    }
}

/// Builder for an explicit [`MusicalContext`].
#[derive(Clone, Debug)]
pub struct MusicalContextBuilder {
    theory: TheoryRef,
    model: ModelRef,
    tuning: Option<TuningReference>,
    temporal: TemporalContext,
    ensemble: EnsembleCapabilities,
    analysis_frame: Option<AnalysisFrameRef>,
    selected_package: Option<PackageRef>,
    seed_path: DeterministicSeedPath,
}

impl MusicalContextBuilder {
    /// Construct a builder with optional fields absent and an empty ensemble.
    #[must_use]
    pub fn new(
        theory: TheoryRef,
        model: ModelRef,
        temporal: TemporalContext,
        seed_path: DeterministicSeedPath,
    ) -> Self {
        Self {
            theory,
            model,
            tuning: None,
            temporal,
            ensemble: EnsembleCapabilities::new(),
            analysis_frame: None,
            selected_package: None,
            seed_path,
        }
    }

    /// Attach a tuning reference.
    #[must_use]
    pub fn with_tuning(mut self, tuning: TuningReference) -> Self {
        self.tuning = Some(tuning);
        self
    }

    /// Attach ensemble capabilities.
    #[must_use]
    pub fn with_ensemble(mut self, ensemble: EnsembleCapabilities) -> Self {
        self.ensemble = ensemble;
        self
    }

    /// Attach an analysis frame.
    #[must_use]
    pub fn with_analysis_frame(mut self, analysis_frame: AnalysisFrameRef) -> Self {
        self.analysis_frame = Some(analysis_frame);
        self
    }

    /// Attach the selected package.
    #[must_use]
    pub fn with_selected_package(mut self, selected_package: PackageRef) -> Self {
        self.selected_package = Some(selected_package);
        self
    }

    /// Validate model compatibility and derive the canonical context identity.
    ///
    /// # Errors
    ///
    /// Returns [`ContextError`] for theory/model mismatch, required missing
    /// fields or capabilities, forbidden supplied fields or capabilities, or
    /// an unsupported temporal carrier.
    pub fn build(self) -> Result<MusicalContext, ContextError> {
        if self.model.theory_id != self.theory.id() {
            return Err(ContextError::ModelTheoryMismatch {
                expected: self.theory.id(),
                actual: self.model.theory_id,
            });
        }
        let requirements = &self.model.requirements;
        validate_field(
            ContextField::Tuning,
            requirements.tuning,
            self.tuning.is_some(),
        )?;
        validate_field(
            ContextField::AnalysisFrame,
            requirements.analysis_frame,
            self.analysis_frame.is_some(),
        )?;
        validate_field(
            ContextField::SelectedPackage,
            requirements.selected_package,
            self.selected_package.is_some(),
        )?;
        if !requirements.supported_temporal_modes.is_empty()
            && !requirements
                .supported_temporal_modes
                .contains(&self.temporal.mode())
        {
            return Err(ContextError::UnsupportedTemporalMode {
                mode: self.temporal.mode(),
            });
        }
        for capability in &requirements.required_capabilities {
            if !self.ensemble.contains(capability) {
                return Err(ContextError::MissingEnsembleCapability {
                    capability: capability.clone(),
                });
            }
        }
        for capability in &requirements.forbidden_capabilities {
            if self.ensemble.contains(capability) {
                return Err(ContextError::IncompatibleEnsembleCapability {
                    capability: capability.clone(),
                });
            }
        }

        let id = derive_context_id(
            &self.theory,
            &self.model,
            self.tuning.as_ref(),
            &self.temporal,
            &self.ensemble,
            self.analysis_frame.as_ref(),
            self.selected_package.as_ref(),
            &self.seed_path,
        );
        Ok(MusicalContext {
            id,
            theory: self.theory,
            model: self.model,
            tuning: self.tuning,
            temporal: self.temporal,
            ensemble: self.ensemble,
            analysis_frame: self.analysis_frame,
            selected_package: self.selected_package,
            seed_path: self.seed_path,
        })
    }
}

fn validate_field(
    field: ContextField,
    requirement: FieldRequirement,
    present: bool,
) -> Result<(), ContextError> {
    match (requirement, present) {
        (FieldRequirement::Required, false) => Err(ContextError::MissingField { field }),
        (FieldRequirement::Forbidden, true) => Err(ContextError::IncompatibleField { field }),
        _ => Ok(()),
    }
}

/// Context construction or compatibility diagnostic.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum ContextError {
    /// Stable reference text was invalid.
    #[error(transparent)]
    Reference(#[from] ReferenceError),
    /// Meter values were not positive.
    #[error("meter must have positive beats and beat unit, got {beats_per_cycle}/{beat_unit}")]
    InvalidMeter {
        /// Invalid numerator.
        beats_per_cycle: u32,
        /// Invalid beat unit.
        beat_unit: u32,
    },
    /// A cycle had no groups.
    #[error("cycle must contain at least one group")]
    EmptyCycle,
    /// A cycle group was empty.
    #[error("cycle group {index} must contain at least one pulse")]
    ZeroCycleGroup {
        /// Zero-based group index.
        index: usize,
    },
    /// Summing cycle pulses overflowed.
    #[error("cycle pulse count exceeds u32")]
    CycleOverflow,
    /// A cycle anchor was outside the cycle.
    #[error("cycle anchor {anchor} is outside pulse count {pulses}")]
    CycleAnchorOutOfRange {
        /// Invalid anchor.
        anchor: u32,
        /// Total pulse count.
        pulses: u32,
    },
    /// A bounded live horizon ended before or at its start.
    #[error("live horizon end {known_until:?} must be later than start {starts_at}")]
    InvalidLiveHorizon {
        /// Horizon start.
        starts_at: Ticks,
        /// Invalid known end.
        known_until: Option<Ticks>,
    },
    /// Simultaneous-entity capability was zero.
    #[error("maximum simultaneous entities must be positive")]
    ZeroPolyphony,
    /// A capability was both required and forbidden.
    #[error("capability `{}` cannot be both required and forbidden", capability.as_str())]
    CapabilityRequirementConflict {
        /// Conflicting capability.
        capability: CapabilityName,
    },
    /// Composite operations disagreed on whether a context field may exist.
    #[error("composite context requirements conflict for field {field:?}")]
    CompositeFieldRequirementConflict {
        /// Conflicting field.
        field: ContextField,
    },
    /// Composite operations shared no supported temporal carrier.
    #[error("composite context requirements have no temporal mode in common")]
    NoCommonTemporalMode,
    /// Model refers to another theory.
    #[error("model theory {actual} does not match selected theory {expected}")]
    ModelTheoryMismatch {
        /// Selected theory.
        expected: crate::TheoryId,
        /// Theory referenced by the model.
        actual: crate::TheoryId,
    },
    /// A required optional field was absent.
    #[error("model requires context field {field:?}")]
    MissingField {
        /// Missing field.
        field: ContextField,
    },
    /// A supplied optional field was incompatible.
    #[error("model forbids context field {field:?}")]
    IncompatibleField {
        /// Incompatible field.
        field: ContextField,
    },
    /// The model does not accept the selected temporal carrier.
    #[error("model does not support temporal mode {mode:?}")]
    UnsupportedTemporalMode {
        /// Unsupported mode.
        mode: TemporalMode,
    },
    /// An ensemble capability required by the model was absent.
    #[error("model requires ensemble capability `{}`", capability.as_str())]
    MissingEnsembleCapability {
        /// Missing capability.
        capability: CapabilityName,
    },
    /// An ensemble advertised a capability forbidden by the model.
    #[error("ensemble capability `{}` is incompatible with the model", capability.as_str())]
    IncompatibleEnsembleCapability {
        /// Incompatible capability.
        capability: CapabilityName,
    },
    /// A serialized identity did not match its canonical semantic fields.
    #[error("stored {kind} identity does not match canonical semantic fields")]
    StoredIdentityMismatch {
        /// Carrier whose identity failed validation.
        kind: &'static str,
    },
}

fn derive_model_id(
    theory_id: crate::TheoryId,
    key: &str,
    revision: &str,
    requirements: &ModelContextRequirements,
) -> ModelId {
    let mut canonical = CanonicalBytes::new();
    canonical.push_str("key", key);
    canonical.push_str("revision", revision);
    push_requirements(&mut canonical, requirements);
    ModelId::from_parent(theory_id, &canonical)
}

#[allow(clippy::too_many_arguments)]
fn derive_context_id(
    theory: &TheoryRef,
    model: &ModelRef,
    tuning: Option<&TuningReference>,
    temporal: &TemporalContext,
    ensemble: &EnsembleCapabilities,
    analysis_frame: Option<&AnalysisFrameRef>,
    selected_package: Option<&PackageRef>,
    seed_path: &DeterministicSeedPath,
) -> ContextId {
    let mut canonical = CanonicalBytes::new();
    canonical.push_id("theory", theory.id().semantic_id());
    canonical.push_id("model", model.id().semantic_id());
    push_tuning(&mut canonical, tuning);
    push_temporal(&mut canonical, temporal);
    push_ensemble(&mut canonical, ensemble);
    match analysis_frame {
        Some(frame) => {
            canonical.push_bool("has_analysis_frame", true);
            canonical.push_id("analysis_frame", frame.id().semantic_id());
        }
        None => canonical.push_bool("has_analysis_frame", false),
    }
    match selected_package {
        Some(package) => {
            canonical.push_bool("has_package", true);
            canonical.push_str("package_key", package.key());
            canonical.push_str("package_version", package.version());
        }
        None => canonical.push_bool("has_package", false),
    }
    canonical.push_u64("seed_root", seed_path.root);
    for segment in &seed_path.segments {
        match segment {
            SeedPathSegment::Name(name) => canonical.push_str("seed_name", name),
            SeedPathSegment::SemanticId(id) => canonical.push_id("seed_id", *id),
            SeedPathSegment::Iteration(iteration) => {
                canonical.push_u64("seed_iteration", *iteration);
            }
        }
    }
    ContextId::from_parent(model.id(), &canonical)
}

fn push_requirements(canonical: &mut CanonicalBytes, requirements: &ModelContextRequirements) {
    canonical.push_u64("tuning_requirement", requirement_tag(requirements.tuning));
    canonical.push_u64(
        "analysis_requirement",
        requirement_tag(requirements.analysis_frame),
    );
    canonical.push_u64(
        "package_requirement",
        requirement_tag(requirements.selected_package),
    );
    for mode in &requirements.supported_temporal_modes {
        canonical.push_u64("temporal_mode", temporal_mode_tag(*mode));
    }
    for capability in &requirements.required_capabilities {
        canonical.push_str("required_capability", capability.as_str());
    }
    for capability in &requirements.forbidden_capabilities {
        canonical.push_str("forbidden_capability", capability.as_str());
    }
}

const fn requirement_tag(requirement: FieldRequirement) -> u64 {
    match requirement {
        FieldRequirement::Optional => 0,
        FieldRequirement::Required => 1,
        FieldRequirement::Forbidden => 2,
    }
}

const fn temporal_mode_tag(mode: TemporalMode) -> u64 {
    match mode {
        TemporalMode::Meter => 0,
        TemporalMode::Cycle => 1,
        TemporalMode::Free => 2,
        TemporalMode::LiveHorizon => 3,
    }
}

fn push_tuning(canonical: &mut CanonicalBytes, tuning: Option<&TuningReference>) {
    let Some(tuning) = tuning else {
        canonical.push_bool("has_tuning", false);
        return;
    };
    canonical.push_bool("has_tuning", true);
    match tuning {
        TuningReference::EqualDivision(value) => push_equal_division(canonical, value),
        TuningReference::Ratios(value) => push_ratio_tuning(canonical, value),
        TuningReference::Frequencies(value) => push_frequency_tuning(canonical, value),
        TuningReference::Named(value) => push_named_tuning(canonical, value),
    }
}

fn push_equal_division(canonical: &mut CanonicalBytes, tuning: &EqualDivisionTuning) {
    canonical.push_str("tuning_kind", "equal_division");
    canonical.push_u64("divisions", u64::from(tuning.divisions()));
    push_ratio(canonical, "period", tuning.period());
    if let Some(anchor) = tuning.anchor() {
        canonical.push_bool("has_anchor", true);
        canonical.push_str("anchor_label", anchor.label());
        canonical.push_u64("anchor_hz_bits", anchor.frequency().hz().to_bits());
    } else {
        canonical.push_bool("has_anchor", false);
    }
}

fn push_ratio_tuning(canonical: &mut CanonicalBytes, tuning: &RatioTuning) {
    canonical.push_str("tuning_kind", "ratios");
    for ratio in tuning.ratios() {
        push_ratio(canonical, "degree", *ratio);
    }
    if let Some(period) = tuning.period() {
        canonical.push_bool("has_period", true);
        push_ratio(canonical, "period", period);
    } else {
        canonical.push_bool("has_period", false);
    }
}

fn push_frequency_tuning(canonical: &mut CanonicalBytes, tuning: &FrequencyTuning) {
    canonical.push_str("tuning_kind", "frequencies");
    for frequency in tuning.frequencies() {
        canonical.push_str("frequency_label", frequency.label());
        canonical.push_u64("frequency_hz_bits", frequency.frequency().hz().to_bits());
    }
}

fn push_named_tuning(canonical: &mut CanonicalBytes, tuning: &NamedTuningRef) {
    canonical.push_str("tuning_kind", "named");
    canonical.push_str("tuning_key", tuning.key());
    canonical.push_str("tuning_revision", tuning.revision());
}

fn push_ratio(canonical: &mut CanonicalBytes, field: &str, ratio: crate::TuningRatio) {
    canonical.push_u64(&format!("{field}_numerator"), ratio.numerator());
    canonical.push_u64(&format!("{field}_denominator"), ratio.denominator());
}

fn push_temporal(canonical: &mut CanonicalBytes, temporal: &TemporalContext) {
    match temporal {
        TemporalContext::Meter(meter) => {
            canonical.push_str("temporal_kind", "meter");
            canonical.push_u64("beats_per_cycle", u64::from(meter.beats_per_cycle()));
            canonical.push_u64("beat_unit", u64::from(meter.beat_unit()));
        }
        TemporalContext::Cycle(cycle) => {
            canonical.push_str("temporal_kind", "cycle");
            for group in cycle.groups() {
                canonical.push_u64("cycle_group", u64::from(*group));
            }
            canonical.push_u64("cycle_anchor", u64::from(cycle.anchor()));
        }
        TemporalContext::Free => canonical.push_str("temporal_kind", "free"),
        TemporalContext::LiveHorizon(horizon) => {
            canonical.push_str("temporal_kind", "live_horizon");
            canonical.push_i64("horizon_start", horizon.starts_at());
            if let Some(end) = horizon.known_until() {
                canonical.push_bool("horizon_open", false);
                canonical.push_i64("horizon_end", end);
            } else {
                canonical.push_bool("horizon_open", true);
            }
        }
    }
}

fn push_ensemble(canonical: &mut CanonicalBytes, ensemble: &EnsembleCapabilities) {
    for capability in ensemble.iter() {
        canonical.push_str("ensemble_capability", capability.as_str());
    }
    match ensemble.max_simultaneous_entities() {
        Some(maximum) => {
            canonical.push_bool("bounded_polyphony", true);
            canonical.push_u64("max_simultaneous_entities", u64::from(maximum));
        }
        None => canonical.push_bool("bounded_polyphony", false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning::{Frequency, FrequencyReference, TuningRatio};

    fn theory(key: &str) -> TheoryRef {
        TheoryRef::new(key, "1").unwrap()
    }

    fn round_trip(context: &MusicalContext) {
        let json = serde_json::to_string_pretty(context).unwrap();
        let decoded: MusicalContext = serde_json::from_str(&json).unwrap();
        assert_eq!(&decoded, context);
        assert_eq!(decoded.id(), context.id());
    }

    #[test]
    fn twelve_tet_context_is_explicit_and_serializable() {
        let theory = theory("western_tonal");
        let requirements = ModelContextRequirements::new()
            .with_tuning(FieldRequirement::Required)
            .with_analysis_frame(FieldRequirement::Required)
            .with_selected_package(FieldRequirement::Required)
            .with_temporal_modes([TemporalMode::Meter]);
        let model = ModelRef::new(&theory, "twelve_tet_tonal", "1", requirements).unwrap();
        let tuning = EqualDivisionTuning::new(
            12,
            TuningRatio::new(2, 1).unwrap(),
            Some(FrequencyReference::new("concert_a", Frequency::new(440.0).unwrap()).unwrap()),
        )
        .unwrap();
        let context = MusicalContext::builder(
            theory,
            model,
            TemporalContext::Meter(MeterContext::new(4, 4).unwrap()),
            DeterministicSeedPath::root(7)
                .child_name("movement")
                .unwrap(),
        )
        .with_tuning(TuningReference::EqualDivision(tuning))
        .with_analysis_frame(AnalysisFrameRef::new("functional_roman", "1").unwrap())
        .with_selected_package(PackageRef::new("western.tonal", "1.0.0").unwrap())
        .build()
        .unwrap();

        assert!(matches!(
            context.tuning(),
            Some(TuningReference::EqualDivision(tuning)) if tuning.divisions() == 12
        ));
        round_trip(&context);
    }

    #[test]
    fn non_twelve_tet_ratio_and_frequency_contexts_have_canonical_ids() {
        let theory = theory("spectral");
        let model = ModelRef::new(
            &theory,
            "ratio_spectrum",
            "1",
            ModelContextRequirements::new().with_tuning(FieldRequirement::Required),
        )
        .unwrap();
        let ratio_tuning = RatioTuning::new(
            vec![
                TuningRatio::new(1, 1).unwrap(),
                TuningRatio::new(5, 4).unwrap(),
                TuningRatio::new(3, 2).unwrap(),
            ],
            Some(TuningRatio::new(2, 1).unwrap()),
        )
        .unwrap();
        let first = MusicalContext::builder(
            theory.clone(),
            model.clone(),
            TemporalContext::Free,
            DeterministicSeedPath::root(11),
        )
        .with_tuning(TuningReference::Ratios(ratio_tuning))
        .build()
        .unwrap();
        let equivalent_ratio_tuning = RatioTuning::new(
            vec![
                TuningRatio::new(2, 2).unwrap(),
                TuningRatio::new(10, 8).unwrap(),
                TuningRatio::new(6, 4).unwrap(),
            ],
            Some(TuningRatio::new(4, 2).unwrap()),
        )
        .unwrap();
        let repeated = MusicalContext::builder(
            theory.clone(),
            model.clone(),
            TemporalContext::Free,
            DeterministicSeedPath::root(11),
        )
        .with_tuning(TuningReference::Ratios(equivalent_ratio_tuning))
        .build()
        .unwrap();
        assert_eq!(first.id(), repeated.id());
        round_trip(&first);

        let frequencies = FrequencyTuning::new(vec![
            FrequencyReference::new("partial_1", Frequency::new(110.0).unwrap()).unwrap(),
            FrequencyReference::new("partial_7", Frequency::new(770.0).unwrap()).unwrap(),
        ])
        .unwrap();
        let frequency_context = MusicalContext::builder(
            theory,
            model,
            TemporalContext::Free,
            DeterministicSeedPath::root(11),
        )
        .with_tuning(TuningReference::Frequencies(frequencies))
        .build()
        .unwrap();
        assert_ne!(first.id(), frequency_context.id());
        round_trip(&frequency_context);

        let edo_theory = TheoryRef::new("equal_division", "1").unwrap();
        let edo_model = ModelRef::new(
            &edo_theory,
            "nineteen_edo",
            "1",
            ModelContextRequirements::new().with_tuning(FieldRequirement::Required),
        )
        .unwrap();
        let edo_19 = EqualDivisionTuning::new(
            19,
            TuningRatio::new(2, 1).unwrap(),
            Some(FrequencyReference::new("reference", Frequency::new(440.0).unwrap()).unwrap()),
        )
        .unwrap();
        let edo_context = MusicalContext::builder(
            edo_theory,
            edo_model,
            TemporalContext::Free,
            DeterministicSeedPath::root(19),
        )
        .with_tuning(TuningReference::EqualDivision(edo_19))
        .build()
        .unwrap();
        assert!(matches!(
            edo_context.tuning(),
            Some(TuningReference::EqualDivision(tuning)) if tuning.divisions() == 19
        ));
        round_trip(&edo_context);
    }

    #[test]
    fn non_pitched_model_uses_no_tuning_and_reports_incompatible_tuning() {
        let theory = theory("onset_cycles");
        let requirements = ModelContextRequirements::new()
            .with_tuning(FieldRequirement::Forbidden)
            .with_temporal_modes([TemporalMode::Cycle]);
        let model = ModelRef::new(&theory, "clave_onsets", "1", requirements).unwrap();
        let cycle = TemporalContext::Cycle(CycleContext::new(vec![3, 3, 2], 0).unwrap());
        let context = MusicalContext::builder(
            theory.clone(),
            model.clone(),
            cycle.clone(),
            DeterministicSeedPath::root(5),
        )
        .build()
        .unwrap();
        assert!(context.tuning().is_none());
        round_trip(&context);

        let tuning = NamedTuningRef::new("irrelevant", "1").unwrap();
        let error = MusicalContext::builder(theory, model, cycle, DeterministicSeedPath::root(5))
            .with_tuning(TuningReference::Named(tuning))
            .build()
            .unwrap_err();
        assert_eq!(
            error,
            ContextError::IncompatibleField {
                field: ContextField::Tuning
            }
        );
    }

    #[test]
    fn open_live_horizon_and_capability_diagnostics_are_typed() {
        let theory = theory("live_gesture");
        let continuous = CapabilityName::new("continuous_control").unwrap();
        let requirements = ModelContextRequirements::new()
            .with_tuning(FieldRequirement::Optional)
            .with_temporal_modes([TemporalMode::LiveHorizon])
            .require_capability(continuous.clone())
            .unwrap();
        let model = ModelRef::new(&theory, "open_horizon", "1", requirements).unwrap();

        let missing = MusicalContext::builder(
            theory.clone(),
            model.clone(),
            TemporalContext::LiveHorizon(LiveHorizon::open(960)),
            DeterministicSeedPath::root(99),
        )
        .build()
        .unwrap_err();
        assert_eq!(
            missing,
            ContextError::MissingEnsembleCapability {
                capability: continuous.clone()
            }
        );

        let context = MusicalContext::builder(
            theory,
            model,
            TemporalContext::LiveHorizon(LiveHorizon::open(960)),
            DeterministicSeedPath::root(99)
                .child_name("performer")
                .unwrap()
                .child_iteration(0),
        )
        .with_ensemble(EnsembleCapabilities::new().with_capability(continuous))
        .build()
        .unwrap();
        let TemporalContext::LiveHorizon(horizon) = context.temporal() else {
            panic!("expected live horizon");
        };
        assert!(horizon.is_open());
        round_trip(&context);

        let discrete = CapabilityName::new("discrete_control").unwrap();
        let forbidden_model = ModelRef::new(
            context.theory(),
            "continuous_only",
            "1",
            ModelContextRequirements::new()
                .forbid_capability(discrete.clone())
                .unwrap(),
        )
        .unwrap();
        let incompatible = MusicalContext::builder(
            context.theory().clone(),
            forbidden_model,
            TemporalContext::Free,
            DeterministicSeedPath::root(2),
        )
        .with_ensemble(EnsembleCapabilities::new().with_capability(discrete.clone()))
        .build()
        .unwrap_err();
        assert_eq!(
            incompatible,
            ContextError::IncompatibleEnsembleCapability {
                capability: discrete
            }
        );
    }

    #[test]
    fn missing_fields_and_unsupported_temporal_modes_are_typed() {
        let theory = theory("pitched");
        let requirements = ModelContextRequirements::new()
            .with_tuning(FieldRequirement::Required)
            .with_temporal_modes([TemporalMode::Meter]);
        let model = ModelRef::new(&theory, "metered_pitch", "1", requirements).unwrap();
        assert_eq!(
            MusicalContext::builder(
                theory.clone(),
                model.clone(),
                TemporalContext::Meter(MeterContext::new(7, 8).unwrap()),
                DeterministicSeedPath::root(0),
            )
            .build()
            .unwrap_err(),
            ContextError::MissingField {
                field: ContextField::Tuning
            }
        );

        let tuning = TuningReference::Named(NamedTuningRef::new("twelve_tet", "1").unwrap());
        assert_eq!(
            MusicalContext::builder(
                theory,
                model,
                TemporalContext::Free,
                DeterministicSeedPath::root(0),
            )
            .with_tuning(tuning)
            .build()
            .unwrap_err(),
            ContextError::UnsupportedTemporalMode {
                mode: TemporalMode::Free
            }
        );
    }

    #[test]
    fn tampered_context_identity_is_rejected_during_deserialization() {
        let theory = theory("identity");
        let model = ModelRef::new(
            &theory,
            "identity_model",
            "1",
            ModelContextRequirements::new(),
        )
        .unwrap();
        let context = MusicalContext::builder(
            theory,
            model,
            TemporalContext::Free,
            DeterministicSeedPath::root(1),
        )
        .build()
        .unwrap();
        let mut value = serde_json::to_value(context).unwrap();
        value["id"] = serde_json::to_value(ContextId::from_canonical_slice(b"tampered")).unwrap();
        let error = serde_json::from_value::<MusicalContext>(value).unwrap_err();
        assert!(error.to_string().contains("stored context identity"));
    }

    #[test]
    fn composite_requirements_join_fields_intersect_time_and_detect_conflicts() {
        let discrete = CapabilityName::new("discrete").unwrap();
        let left = ModelContextRequirements::new()
            .with_tuning(FieldRequirement::Required)
            .with_temporal_modes([TemporalMode::Meter, TemporalMode::Cycle])
            .require_capability(discrete.clone())
            .unwrap();
        let right = ModelContextRequirements::new()
            .with_temporal_modes([TemporalMode::Cycle, TemporalMode::Free]);
        let combined = left.combine_for_composite(&right).unwrap();
        assert_eq!(combined.tuning(), FieldRequirement::Required);
        assert_eq!(
            combined.supported_temporal_modes(),
            &BTreeSet::from([TemporalMode::Cycle])
        );
        assert!(combined.required_capabilities().contains(&discrete));

        let forbidden = ModelContextRequirements::new().with_tuning(FieldRequirement::Forbidden);
        assert!(matches!(
            left.combine_for_composite(&forbidden),
            Err(ContextError::CompositeFieldRequirementConflict {
                field: ContextField::Tuning
            })
        ));
        let no_common = ModelContextRequirements::new().with_temporal_modes([TemporalMode::Meter]);
        assert!(matches!(
            right.combine_for_composite(&no_common),
            Err(ContextError::NoCommonTemporalMode)
        ));
    }
}
