//! Explicit theory/model references and musical interpretation contexts.

use std::collections::{BTreeMap, BTreeSet};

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

/// Inclusive range on a named, package-interpreted capability coordinate.
///
/// The core deliberately does not assign a keyboard, staff, MIDI, or
/// modulo-12 meaning to the coordinate. A package names both the dimension
/// (for example `sounding.pitch`, `string`, or `fret`) and its unit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "CapabilityRangeWire", into = "CapabilityRangeWire")]
pub struct CapabilityRange {
    dimension: CapabilityName,
    unit: CapabilityName,
    minimum: i64,
    maximum: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct CapabilityRangeWire {
    dimension: CapabilityName,
    unit: CapabilityName,
    minimum: i64,
    maximum: i64,
}

impl CapabilityRange {
    /// Construct an inclusive coordinate range.
    ///
    /// # Errors
    ///
    /// Returns [`ContextError::InvalidCapabilityRange`] when `minimum` is
    /// greater than `maximum`.
    pub fn new(
        dimension: CapabilityName,
        unit: CapabilityName,
        minimum: i64,
        maximum: i64,
    ) -> Result<Self, ContextError> {
        if minimum > maximum {
            return Err(ContextError::InvalidCapabilityRange {
                dimension,
                minimum,
                maximum,
            });
        }
        Ok(Self {
            dimension,
            unit,
            minimum,
            maximum,
        })
    }

    /// Return the package-defined coordinate name.
    #[must_use]
    pub const fn dimension(&self) -> &CapabilityName {
        &self.dimension
    }

    /// Return the package-defined unit name.
    #[must_use]
    pub const fn unit(&self) -> &CapabilityName {
        &self.unit
    }

    /// Return the inclusive lower bound.
    #[must_use]
    pub const fn minimum(&self) -> i64 {
        self.minimum
    }

    /// Return the inclusive upper bound.
    #[must_use]
    pub const fn maximum(&self) -> i64 {
        self.maximum
    }

    /// Return whether `value` lies inside the inclusive range.
    #[must_use]
    pub const fn contains(&self, value: i64) -> bool {
        value >= self.minimum && value <= self.maximum
    }
}

impl From<CapabilityRange> for CapabilityRangeWire {
    fn from(value: CapabilityRange) -> Self {
        Self {
            dimension: value.dimension,
            unit: value.unit,
            minimum: value.minimum,
            maximum: value.maximum,
        }
    }
}

impl TryFrom<CapabilityRangeWire> for CapabilityRange {
    type Error = ContextError;

    fn try_from(value: CapabilityRangeWire) -> Result<Self, Self::Error> {
        Self::new(value.dimension, value.unit, value.minimum, value.maximum)
    }
}

/// How an instrument can alter tuning after an entity is assigned.
///
/// This ordering is capability-based, not a temperament model: tuning systems
/// and pitch coordinates remain package data.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum TuningControl {
    /// The instrument uses the context's fixed tuning.
    #[default]
    Fixed,
    /// One shared tuning state may change between discrete events.
    SharedStepwise,
    /// Each sounding entity may select a discrete tuning state.
    PerEntityStepwise,
    /// One shared tuning state may vary continuously.
    SharedContinuous,
    /// Each sounding entity may vary continuously.
    PerEntityContinuous,
}

impl TuningControl {
    /// Return whether this control supports a requested minimum mode.
    #[must_use]
    pub const fn supports(self, required: Self) -> bool {
        match required {
            Self::Fixed => true,
            Self::SharedStepwise => !matches!(self, Self::Fixed),
            Self::PerEntityStepwise => {
                matches!(self, Self::PerEntityStepwise | Self::PerEntityContinuous)
            }
            Self::SharedContinuous => {
                matches!(self, Self::SharedContinuous | Self::PerEntityContinuous)
            }
            Self::PerEntityContinuous => matches!(self, Self::PerEntityContinuous),
        }
    }
}

/// Backend-neutral output form an instrument can materialize.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputCapability {
    /// Time-stamped discrete entities.
    DiscreteEvents,
    /// Sampled or piecewise-continuous control signals.
    ContinuousSignals,
    /// Independently addressable per-entity controls.
    PerEntityControls,
}

/// Capability model for one named instrument or ensemble role profile.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "InstrumentWire", into = "InstrumentWire")]
pub struct InstrumentCapabilities {
    sounding_ranges: BTreeMap<CapabilityName, CapabilityRange>,
    physical_positions: BTreeMap<CapabilityName, CapabilityRange>,
    max_simultaneous_entities: u32,
    tuning_control: TuningControl,
    bend_range: Option<CapabilityRange>,
    max_divisi_parts: u32,
    outputs: BTreeSet<OutputCapability>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct InstrumentWire {
    sounding_ranges: BTreeMap<CapabilityName, CapabilityRange>,
    physical_positions: BTreeMap<CapabilityName, CapabilityRange>,
    max_simultaneous_entities: u32,
    tuning_control: TuningControl,
    bend_range: Option<CapabilityRange>,
    max_divisi_parts: u32,
    outputs: BTreeSet<OutputCapability>,
}

impl InstrumentCapabilities {
    /// Construct a monophonic fixed-tuning discrete-event profile.
    #[must_use]
    pub fn new() -> Self {
        Self {
            sounding_ranges: BTreeMap::new(),
            physical_positions: BTreeMap::new(),
            max_simultaneous_entities: 1,
            tuning_control: TuningControl::Fixed,
            bend_range: None,
            max_divisi_parts: 1,
            outputs: BTreeSet::from([OutputCapability::DiscreteEvents]),
        }
    }

    /// Add a sounding-coordinate range.
    ///
    /// # Errors
    ///
    /// Returns [`ContextError::DuplicateCapabilityDimension`] when another
    /// range already uses the same dimension.
    pub fn with_sounding_range(mut self, range: CapabilityRange) -> Result<Self, ContextError> {
        insert_range(&mut self.sounding_ranges, range)?;
        Ok(self)
    }

    /// Add a physical-position or fingering-coordinate range.
    ///
    /// # Errors
    ///
    /// Returns [`ContextError::DuplicateCapabilityDimension`] when another
    /// position already uses the same dimension.
    pub fn with_physical_position(mut self, range: CapabilityRange) -> Result<Self, ContextError> {
        insert_range(&mut self.physical_positions, range)?;
        Ok(self)
    }

    /// Set the maximum simultaneous entities.
    ///
    /// # Errors
    ///
    /// Returns [`ContextError::ZeroPolyphony`] for zero.
    pub fn with_max_simultaneous_entities(mut self, maximum: u32) -> Result<Self, ContextError> {
        if maximum == 0 {
            return Err(ContextError::ZeroPolyphony);
        }
        self.max_simultaneous_entities = maximum;
        Ok(self)
    }

    /// Set the available tuning control.
    #[must_use]
    pub const fn with_tuning_control(mut self, control: TuningControl) -> Self {
        self.tuning_control = control;
        self
    }

    /// Set the package-interpreted bend range.
    #[must_use]
    pub fn with_bend_range(mut self, range: CapabilityRange) -> Self {
        self.bend_range = Some(range);
        self
    }

    /// Set the maximum number of independently realized divisi parts.
    ///
    /// # Errors
    ///
    /// Returns [`ContextError::ZeroDivisi`] for zero.
    pub fn with_max_divisi_parts(mut self, maximum: u32) -> Result<Self, ContextError> {
        if maximum == 0 {
            return Err(ContextError::ZeroDivisi);
        }
        self.max_divisi_parts = maximum;
        Ok(self)
    }

    /// Add an output capability.
    #[must_use]
    pub fn with_output(mut self, output: OutputCapability) -> Self {
        self.outputs.insert(output);
        self
    }

    /// Replace the supported output forms.
    ///
    /// # Errors
    ///
    /// Returns [`ContextError::EmptyOutputCapabilities`] when the iterator is
    /// empty.
    pub fn with_outputs(
        mut self,
        outputs: impl IntoIterator<Item = OutputCapability>,
    ) -> Result<Self, ContextError> {
        self.outputs = outputs.into_iter().collect();
        if self.outputs.is_empty() {
            return Err(ContextError::EmptyOutputCapabilities);
        }
        Ok(self)
    }

    /// Return sounding-coordinate ranges in canonical dimension order.
    #[must_use]
    pub const fn sounding_ranges(&self) -> &BTreeMap<CapabilityName, CapabilityRange> {
        &self.sounding_ranges
    }

    /// Return physical-position ranges in canonical dimension order.
    #[must_use]
    pub const fn physical_positions(&self) -> &BTreeMap<CapabilityName, CapabilityRange> {
        &self.physical_positions
    }

    /// Return the maximum simultaneous entities.
    #[must_use]
    pub const fn max_simultaneous_entities(&self) -> u32 {
        self.max_simultaneous_entities
    }

    /// Return the available tuning control.
    #[must_use]
    pub const fn tuning_control(&self) -> TuningControl {
        self.tuning_control
    }

    /// Return the optional bend range.
    #[must_use]
    pub const fn bend_range(&self) -> Option<&CapabilityRange> {
        self.bend_range.as_ref()
    }

    /// Return the maximum independently realized divisi parts.
    #[must_use]
    pub const fn max_divisi_parts(&self) -> u32 {
        self.max_divisi_parts
    }

    /// Return supported output forms.
    #[must_use]
    pub const fn outputs(&self) -> &BTreeSet<OutputCapability> {
        &self.outputs
    }

    /// Validate a backend-neutral realization demand before rendering.
    ///
    /// # Errors
    ///
    /// Returns the first exact unsupported dimension, value, tuning mode,
    /// polyphony, divisi, bend, or output demand.
    pub fn validate_demand(&self, demand: &InstrumentDemand) -> Result<(), ContextError> {
        demand.validate()?;
        if demand.simultaneous_entities > self.max_simultaneous_entities {
            return Err(ContextError::PolyphonyExceeded {
                requested: demand.simultaneous_entities,
                maximum: self.max_simultaneous_entities,
            });
        }
        if demand.divisi_parts > self.max_divisi_parts {
            return Err(ContextError::DivisiExceeded {
                requested: demand.divisi_parts,
                maximum: self.max_divisi_parts,
            });
        }
        if !self.tuning_control.supports(demand.tuning_control) {
            return Err(ContextError::UnsupportedTuningControl {
                requested: demand.tuning_control,
                available: self.tuning_control,
            });
        }
        if !self.outputs.contains(&demand.output) {
            return Err(ContextError::UnsupportedOutput {
                requested: demand.output,
            });
        }
        validate_coordinates(&self.sounding_ranges, &demand.sounding_coordinates)?;
        validate_coordinates(&self.physical_positions, &demand.physical_positions)?;
        if let Some(bend) = &demand.bend {
            let Some(available) = &self.bend_range else {
                return Err(ContextError::UnsupportedBend);
            };
            if available.dimension != bend.dimension
                || available.unit != bend.unit
                || !available.contains(bend.value)
            {
                return Err(ContextError::BendOutOfRange {
                    dimension: bend.dimension.clone(),
                    value: bend.value,
                });
            }
        }
        Ok(())
    }

    fn validate(&self) -> Result<(), ContextError> {
        if self.max_simultaneous_entities == 0 {
            return Err(ContextError::ZeroPolyphony);
        }
        if self.max_divisi_parts == 0 {
            return Err(ContextError::ZeroDivisi);
        }
        if self.outputs.is_empty() {
            return Err(ContextError::EmptyOutputCapabilities);
        }
        validate_range_map(&self.sounding_ranges)?;
        validate_range_map(&self.physical_positions)?;
        Ok(())
    }
}

impl Default for InstrumentCapabilities {
    fn default() -> Self {
        Self::new()
    }
}

impl From<InstrumentCapabilities> for InstrumentWire {
    fn from(value: InstrumentCapabilities) -> Self {
        Self {
            sounding_ranges: value.sounding_ranges,
            physical_positions: value.physical_positions,
            max_simultaneous_entities: value.max_simultaneous_entities,
            tuning_control: value.tuning_control,
            bend_range: value.bend_range,
            max_divisi_parts: value.max_divisi_parts,
            outputs: value.outputs,
        }
    }
}

impl TryFrom<InstrumentWire> for InstrumentCapabilities {
    type Error = ContextError;

    fn try_from(value: InstrumentWire) -> Result<Self, Self::Error> {
        let capabilities = Self {
            sounding_ranges: value.sounding_ranges,
            physical_positions: value.physical_positions,
            max_simultaneous_entities: value.max_simultaneous_entities,
            tuning_control: value.tuning_control,
            bend_range: value.bend_range,
            max_divisi_parts: value.max_divisi_parts,
            outputs: value.outputs,
        };
        capabilities.validate()?;
        Ok(capabilities)
    }
}

/// One exact coordinate value requested from an instrument profile.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityCoordinate {
    dimension: CapabilityName,
    unit: CapabilityName,
    value: i64,
}

impl CapabilityCoordinate {
    /// Construct a coordinate demand.
    #[must_use]
    pub const fn new(dimension: CapabilityName, unit: CapabilityName, value: i64) -> Self {
        Self {
            dimension,
            unit,
            value,
        }
    }

    /// Return the dimension.
    #[must_use]
    pub const fn dimension(&self) -> &CapabilityName {
        &self.dimension
    }

    /// Return the unit.
    #[must_use]
    pub const fn unit(&self) -> &CapabilityName {
        &self.unit
    }

    /// Return the requested value.
    #[must_use]
    pub const fn value(&self) -> i64 {
        self.value
    }
}

/// Backend-neutral requirements for one candidate instrument assignment.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "InstrumentDemandWire", into = "InstrumentDemandWire")]
pub struct InstrumentDemand {
    sounding_coordinates: Vec<CapabilityCoordinate>,
    physical_positions: Vec<CapabilityCoordinate>,
    simultaneous_entities: u32,
    tuning_control: TuningControl,
    bend: Option<CapabilityCoordinate>,
    divisi_parts: u32,
    output: OutputCapability,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct InstrumentDemandWire {
    sounding_coordinates: Vec<CapabilityCoordinate>,
    physical_positions: Vec<CapabilityCoordinate>,
    simultaneous_entities: u32,
    tuning_control: TuningControl,
    bend: Option<CapabilityCoordinate>,
    divisi_parts: u32,
    output: OutputCapability,
}

impl InstrumentDemand {
    /// Construct a monophonic fixed-tuning discrete-event demand.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            sounding_coordinates: Vec::new(),
            physical_positions: Vec::new(),
            simultaneous_entities: 1,
            tuning_control: TuningControl::Fixed,
            bend: None,
            divisi_parts: 1,
            output: OutputCapability::DiscreteEvents,
        }
    }

    /// Add a sounding-coordinate demand.
    #[must_use]
    pub fn with_sounding_coordinate(mut self, coordinate: CapabilityCoordinate) -> Self {
        self.sounding_coordinates.push(coordinate);
        self
    }

    /// Add a physical-position or fingering demand.
    #[must_use]
    pub fn with_physical_position(mut self, coordinate: CapabilityCoordinate) -> Self {
        self.physical_positions.push(coordinate);
        self
    }

    /// Request a simultaneous-entity count.
    #[must_use]
    pub const fn with_simultaneous_entities(mut self, count: u32) -> Self {
        self.simultaneous_entities = count;
        self
    }

    /// Request a minimum tuning-control mode.
    #[must_use]
    pub const fn with_tuning_control(mut self, control: TuningControl) -> Self {
        self.tuning_control = control;
        self
    }

    /// Request an exact bend coordinate.
    #[must_use]
    pub fn with_bend(mut self, bend: CapabilityCoordinate) -> Self {
        self.bend = Some(bend);
        self
    }

    /// Request a divisi part count.
    #[must_use]
    pub const fn with_divisi_parts(mut self, count: u32) -> Self {
        self.divisi_parts = count;
        self
    }

    /// Request an output form.
    #[must_use]
    pub const fn with_output(mut self, output: OutputCapability) -> Self {
        self.output = output;
        self
    }

    /// Return sounding-coordinate demands in source order.
    #[must_use]
    pub fn sounding_coordinates(&self) -> &[CapabilityCoordinate] {
        &self.sounding_coordinates
    }

    /// Return physical-position demands in source order.
    #[must_use]
    pub fn physical_positions(&self) -> &[CapabilityCoordinate] {
        &self.physical_positions
    }

    /// Return the requested simultaneous-entity count.
    #[must_use]
    pub const fn simultaneous_entities(&self) -> u32 {
        self.simultaneous_entities
    }

    /// Return the requested minimum tuning control.
    #[must_use]
    pub const fn tuning_control(&self) -> TuningControl {
        self.tuning_control
    }

    /// Return the optional bend demand.
    #[must_use]
    pub const fn bend(&self) -> Option<&CapabilityCoordinate> {
        self.bend.as_ref()
    }

    /// Return the requested divisi part count.
    #[must_use]
    pub const fn divisi_parts(&self) -> u32 {
        self.divisi_parts
    }

    /// Return the requested output form.
    #[must_use]
    pub const fn output(&self) -> OutputCapability {
        self.output
    }

    fn validate(&self) -> Result<(), ContextError> {
        if self.simultaneous_entities == 0 {
            return Err(ContextError::ZeroPolyphony);
        }
        if self.divisi_parts == 0 {
            return Err(ContextError::ZeroDivisi);
        }
        validate_unique_coordinates(&self.sounding_coordinates)?;
        validate_unique_coordinates(&self.physical_positions)?;
        Ok(())
    }
}

impl Default for InstrumentDemand {
    fn default() -> Self {
        Self::new()
    }
}

impl From<InstrumentDemand> for InstrumentDemandWire {
    fn from(value: InstrumentDemand) -> Self {
        Self {
            sounding_coordinates: value.sounding_coordinates,
            physical_positions: value.physical_positions,
            simultaneous_entities: value.simultaneous_entities,
            tuning_control: value.tuning_control,
            bend: value.bend,
            divisi_parts: value.divisi_parts,
            output: value.output,
        }
    }
}

impl TryFrom<InstrumentDemandWire> for InstrumentDemand {
    type Error = ContextError;

    fn try_from(value: InstrumentDemandWire) -> Result<Self, Self::Error> {
        let demand = Self {
            sounding_coordinates: value.sounding_coordinates,
            physical_positions: value.physical_positions,
            simultaneous_entities: value.simultaneous_entities,
            tuning_control: value.tuning_control,
            bend: value.bend,
            divisi_parts: value.divisi_parts,
            output: value.output,
        };
        demand.validate()?;
        Ok(demand)
    }
}

/// Capabilities available to a realization ensemble.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "EnsembleWire", into = "EnsembleWire")]
pub struct EnsembleCapabilities {
    capabilities: BTreeSet<CapabilityName>,
    max_simultaneous_entities: Option<u32>,
    instrument_profiles: BTreeMap<CapabilityName, InstrumentCapabilities>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct EnsembleWire {
    capabilities: BTreeSet<CapabilityName>,
    max_simultaneous_entities: Option<u32>,
    instrument_profiles: BTreeMap<CapabilityName, InstrumentCapabilities>,
}

impl EnsembleCapabilities {
    /// Construct an empty, unbounded capability set.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            capabilities: BTreeSet::new(),
            max_simultaneous_entities: None,
            instrument_profiles: BTreeMap::new(),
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

    /// Register a named instrument or ensemble-role profile.
    ///
    /// # Errors
    ///
    /// Returns [`ContextError::DuplicateInstrumentProfile`] rather than
    /// silently replacing a profile.
    pub fn with_instrument_profile(
        mut self,
        name: CapabilityName,
        profile: InstrumentCapabilities,
    ) -> Result<Self, ContextError> {
        profile.validate()?;
        if self
            .instrument_profiles
            .insert(name.clone(), profile)
            .is_some()
        {
            return Err(ContextError::DuplicateInstrumentProfile { name });
        }
        Ok(self)
    }

    /// Return registered instrument profiles in canonical name order.
    #[must_use]
    pub const fn instrument_profiles(&self) -> &BTreeMap<CapabilityName, InstrumentCapabilities> {
        &self.instrument_profiles
    }

    /// Validate a demand against a named profile before candidate rendering.
    ///
    /// # Errors
    ///
    /// Returns [`ContextError::UnknownInstrumentProfile`] when the profile is
    /// absent, or the exact profile capability violation otherwise.
    pub fn validate_instrument_demand(
        &self,
        name: &CapabilityName,
        demand: &InstrumentDemand,
    ) -> Result<(), ContextError> {
        self.instrument_profiles
            .get(name)
            .ok_or_else(|| ContextError::UnknownInstrumentProfile { name: name.clone() })?
            .validate_demand(demand)
    }
}

impl From<EnsembleCapabilities> for EnsembleWire {
    fn from(value: EnsembleCapabilities) -> Self {
        Self {
            capabilities: value.capabilities,
            max_simultaneous_entities: value.max_simultaneous_entities,
            instrument_profiles: value.instrument_profiles,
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
            instrument_profiles: value.instrument_profiles,
        })
    }
}

fn insert_range(
    ranges: &mut BTreeMap<CapabilityName, CapabilityRange>,
    range: CapabilityRange,
) -> Result<(), ContextError> {
    let dimension = range.dimension.clone();
    if ranges.insert(dimension.clone(), range).is_some() {
        return Err(ContextError::DuplicateCapabilityDimension { dimension });
    }
    Ok(())
}

fn validate_range_map(
    ranges: &BTreeMap<CapabilityName, CapabilityRange>,
) -> Result<(), ContextError> {
    for (dimension, range) in ranges {
        if dimension != range.dimension() {
            return Err(ContextError::CapabilityDimensionMismatch {
                key: dimension.clone(),
                range: range.dimension().clone(),
            });
        }
    }
    Ok(())
}

fn validate_coordinates(
    ranges: &BTreeMap<CapabilityName, CapabilityRange>,
    coordinates: &[CapabilityCoordinate],
) -> Result<(), ContextError> {
    for coordinate in coordinates {
        let Some(range) = ranges.get(coordinate.dimension()) else {
            return Err(ContextError::UnsupportedCapabilityDimension {
                dimension: coordinate.dimension.clone(),
            });
        };
        if range.unit() != coordinate.unit() || !range.contains(coordinate.value()) {
            return Err(ContextError::CapabilityValueOutOfRange {
                dimension: coordinate.dimension.clone(),
                value: coordinate.value,
            });
        }
    }
    Ok(())
}

fn validate_unique_coordinates(coordinates: &[CapabilityCoordinate]) -> Result<(), ContextError> {
    let mut dimensions = BTreeSet::new();
    for coordinate in coordinates {
        if !dimensions.insert(coordinate.dimension.clone()) {
            return Err(ContextError::DuplicateCapabilityDimension {
                dimension: coordinate.dimension.clone(),
            });
        }
    }
    Ok(())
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
    /// A coordinate range placed its lower bound above its upper bound.
    #[error(
        "capability range `{}` has minimum {minimum} above maximum {maximum}",
        dimension.as_str()
    )]
    InvalidCapabilityRange {
        /// Invalid coordinate dimension.
        dimension: CapabilityName,
        /// Invalid lower bound.
        minimum: i64,
        /// Invalid upper bound.
        maximum: i64,
    },
    /// The same coordinate dimension was registered twice.
    #[error("capability dimension `{}` was registered twice", dimension.as_str())]
    DuplicateCapabilityDimension {
        /// Duplicate dimension.
        dimension: CapabilityName,
    },
    /// A serialized range-map key disagreed with the range's own dimension.
    #[error(
        "capability map key `{}` disagrees with range dimension `{}`",
        key.as_str(),
        range.as_str()
    )]
    CapabilityDimensionMismatch {
        /// Map key.
        key: CapabilityName,
        /// Dimension stored in the range.
        range: CapabilityName,
    },
    /// A demand named a coordinate unsupported by the selected profile.
    #[error(
        "instrument profile does not support capability dimension `{}`",
        dimension.as_str()
    )]
    UnsupportedCapabilityDimension {
        /// Unsupported dimension.
        dimension: CapabilityName,
    },
    /// A demanded coordinate used the wrong unit or exceeded its range.
    #[error(
        "capability value {value} is outside the supported `{}` range or unit",
        dimension.as_str()
    )]
    CapabilityValueOutOfRange {
        /// Rejected dimension.
        dimension: CapabilityName,
        /// Rejected value.
        value: i64,
    },
    /// Instrument divisi capability was zero.
    #[error("maximum divisi parts must be positive")]
    ZeroDivisi,
    /// An instrument profile could not materialize any output form.
    #[error("instrument profile must support at least one output capability")]
    EmptyOutputCapabilities,
    /// The same named instrument profile was registered twice.
    #[error("instrument profile `{}` was registered twice", name.as_str())]
    DuplicateInstrumentProfile {
        /// Duplicate profile name.
        name: CapabilityName,
    },
    /// A demand selected an unknown instrument profile.
    #[error("instrument profile `{}` is not registered", name.as_str())]
    UnknownInstrumentProfile {
        /// Missing profile name.
        name: CapabilityName,
    },
    /// A candidate exceeded an instrument's simultaneous-entity bound.
    #[error("candidate requests {requested} simultaneous entities, maximum is {maximum}")]
    PolyphonyExceeded {
        /// Requested simultaneous entities.
        requested: u32,
        /// Available maximum.
        maximum: u32,
    },
    /// A candidate exceeded an instrument's divisi bound.
    #[error("candidate requests {requested} divisi parts, maximum is {maximum}")]
    DivisiExceeded {
        /// Requested divisi parts.
        requested: u32,
        /// Available maximum.
        maximum: u32,
    },
    /// A candidate required finer tuning control than the profile supports.
    #[error("candidate requests {requested:?} tuning control, available is {available:?}")]
    UnsupportedTuningControl {
        /// Requested minimum control.
        requested: TuningControl,
        /// Available control.
        available: TuningControl,
    },
    /// A candidate requested an unsupported output form.
    #[error("instrument profile does not support {requested:?} output")]
    UnsupportedOutput {
        /// Requested output.
        requested: OutputCapability,
    },
    /// A candidate requested bend from an instrument without bend support.
    #[error("instrument profile does not support bend")]
    UnsupportedBend,
    /// A bend coordinate used the wrong dimension/unit or exceeded its range.
    #[error(
        "bend value {value} is outside the supported `{}` range or unit",
        dimension.as_str()
    )]
    BendOutOfRange {
        /// Rejected bend dimension.
        dimension: CapabilityName,
        /// Rejected bend value.
        value: i64,
    },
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
    for (name, profile) in ensemble.instrument_profiles() {
        canonical.push_str("instrument_profile", name.as_str());
        canonical.push_u64(
            "profile_polyphony",
            u64::from(profile.max_simultaneous_entities()),
        );
        canonical.push_u64(
            "profile_tuning_control",
            tuning_control_tag(profile.tuning_control()),
        );
        canonical.push_u64("profile_divisi", u64::from(profile.max_divisi_parts()));
        for range in profile.sounding_ranges().values() {
            push_capability_range(canonical, "sounding", range);
        }
        for range in profile.physical_positions().values() {
            push_capability_range(canonical, "position", range);
        }
        match profile.bend_range() {
            Some(range) => {
                canonical.push_bool("profile_has_bend", true);
                push_capability_range(canonical, "bend", range);
            }
            None => canonical.push_bool("profile_has_bend", false),
        }
        for output in profile.outputs() {
            canonical.push_u64("profile_output", output_capability_tag(*output));
        }
    }
}

fn push_capability_range(canonical: &mut CanonicalBytes, role: &str, range: &CapabilityRange) {
    canonical.push_str("range_role", role);
    canonical.push_str("range_dimension", range.dimension().as_str());
    canonical.push_str("range_unit", range.unit().as_str());
    canonical.push_i64("range_minimum", range.minimum());
    canonical.push_i64("range_maximum", range.maximum());
}

const fn tuning_control_tag(control: TuningControl) -> u64 {
    match control {
        TuningControl::Fixed => 0,
        TuningControl::SharedStepwise => 1,
        TuningControl::PerEntityStepwise => 2,
        TuningControl::SharedContinuous => 3,
        TuningControl::PerEntityContinuous => 4,
    }
}

const fn output_capability_tag(output: OutputCapability) -> u64 {
    match output {
        OutputCapability::DiscreteEvents => 0,
        OutputCapability::ContinuousSignals => 1,
        OutputCapability::PerEntityControls => 2,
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

    fn range(dimension: &str, unit: &str, minimum: i64, maximum: i64) -> CapabilityRange {
        CapabilityRange::new(
            CapabilityName::new(dimension).unwrap(),
            CapabilityName::new(unit).unwrap(),
            minimum,
            maximum,
        )
        .unwrap()
    }

    fn coordinate(dimension: &str, unit: &str, value: i64) -> CapabilityCoordinate {
        CapabilityCoordinate::new(
            CapabilityName::new(dimension).unwrap(),
            CapabilityName::new(unit).unwrap(),
            value,
        )
    }

    #[test]
    fn instrument_profiles_are_tradition_neutral_and_reject_impossible_candidates() {
        let keyboard = InstrumentCapabilities::new()
            .with_sounding_range(range("sounding.pitch", "midi-note", 21, 108))
            .unwrap()
            .with_physical_position(range("key", "key-index", 0, 87))
            .unwrap()
            .with_max_simultaneous_entities(10)
            .unwrap();
        let guitar = InstrumentCapabilities::new()
            .with_sounding_range(range("sounding.pitch", "midi-note", 40, 88))
            .unwrap()
            .with_physical_position(range("string", "ordinal", 1, 6))
            .unwrap()
            .with_physical_position(range("fret", "ordinal", 0, 24))
            .unwrap()
            .with_bend_range(range("pitch.offset", "millicent", -200_000, 200_000))
            .with_max_simultaneous_entities(6)
            .unwrap();
        let soprano = InstrumentCapabilities::new()
            .with_sounding_range(range(
                "sounding.frequency",
                "millihertz",
                261_626,
                1_046_502,
            ))
            .unwrap()
            .with_tuning_control(TuningControl::SharedContinuous);
        let strings = InstrumentCapabilities::new()
            .with_sounding_range(range("sounding.ratio-exponent", "lattice-step", -32, 32))
            .unwrap()
            .with_physical_position(range("fingerboard.position", "micrometre", 0, 900_000))
            .unwrap()
            .with_tuning_control(TuningControl::PerEntityContinuous)
            .with_max_divisi_parts(8)
            .unwrap()
            .with_output(OutputCapability::ContinuousSignals)
            .with_output(OutputCapability::PerEntityControls);
        let microtonal_controller = InstrumentCapabilities::new()
            .with_sounding_range(range(
                "sounding.frequency",
                "millihertz",
                16_352,
                20_000_000,
            ))
            .unwrap()
            .with_tuning_control(TuningControl::PerEntityStepwise)
            .with_output(OutputCapability::PerEntityControls);

        let ensemble = EnsembleCapabilities::new()
            .with_instrument_profile(CapabilityName::new("keyboard").unwrap(), keyboard)
            .unwrap()
            .with_instrument_profile(CapabilityName::new("guitar").unwrap(), guitar)
            .unwrap()
            .with_instrument_profile(CapabilityName::new("satb.soprano").unwrap(), soprano)
            .unwrap()
            .with_instrument_profile(CapabilityName::new("strings").unwrap(), strings)
            .unwrap()
            .with_instrument_profile(
                CapabilityName::new("microtonal-controller").unwrap(),
                microtonal_controller,
            )
            .unwrap();

        ensemble
            .validate_instrument_demand(
                &CapabilityName::new("keyboard").unwrap(),
                &InstrumentDemand::new()
                    .with_sounding_coordinate(coordinate("sounding.pitch", "midi-note", 60))
                    .with_simultaneous_entities(10),
            )
            .unwrap();
        assert!(matches!(
            ensemble.validate_instrument_demand(
                &CapabilityName::new("keyboard").unwrap(),
                &InstrumentDemand::new().with_sounding_coordinate(coordinate(
                    "sounding.pitch",
                    "midi-note",
                    109
                )),
            ),
            Err(ContextError::CapabilityValueOutOfRange { .. })
        ));
        assert!(matches!(
            ensemble.validate_instrument_demand(
                &CapabilityName::new("guitar").unwrap(),
                &InstrumentDemand::new().with_physical_position(coordinate("fret", "ordinal", 25)),
            ),
            Err(ContextError::CapabilityValueOutOfRange { .. })
        ));
        assert!(matches!(
            ensemble.validate_instrument_demand(
                &CapabilityName::new("satb.soprano").unwrap(),
                &InstrumentDemand::new().with_simultaneous_entities(2),
            ),
            Err(ContextError::PolyphonyExceeded { .. })
        ));
        ensemble
            .validate_instrument_demand(
                &CapabilityName::new("strings").unwrap(),
                &InstrumentDemand::new()
                    .with_divisi_parts(8)
                    .with_tuning_control(TuningControl::PerEntityContinuous)
                    .with_output(OutputCapability::ContinuousSignals),
            )
            .unwrap();
        assert!(matches!(
            ensemble.validate_instrument_demand(
                &CapabilityName::new("microtonal-controller").unwrap(),
                &InstrumentDemand::new().with_tuning_control(TuningControl::PerEntityContinuous),
            ),
            Err(ContextError::UnsupportedTuningControl { .. })
        ));
    }

    #[test]
    fn capability_profiles_are_identity_bearing_and_strictly_serialized() {
        let profile = InstrumentCapabilities::new()
            .with_sounding_range(range("sounding.pitch", "degree", -12, 12))
            .unwrap()
            .with_tuning_control(TuningControl::PerEntityContinuous);
        let ensemble = EnsembleCapabilities::new()
            .with_instrument_profile(CapabilityName::new("voice").unwrap(), profile)
            .unwrap();
        let theory = theory("capability_identity");
        let model = ModelRef::new(
            &theory,
            "capability_identity",
            "1",
            ModelContextRequirements::new(),
        )
        .unwrap();
        let context = MusicalContext::builder(
            theory,
            model,
            TemporalContext::Free,
            DeterministicSeedPath::root(5),
        )
        .with_ensemble(ensemble)
        .build()
        .unwrap();
        round_trip(&context);

        let mut changed = context.ensemble().clone();
        changed = changed
            .with_instrument_profile(
                CapabilityName::new("percussion").unwrap(),
                InstrumentCapabilities::new(),
            )
            .unwrap();
        let rebuilt = MusicalContext::builder(
            context.theory().clone(),
            context.model().clone(),
            context.temporal().clone(),
            context.seed_path().clone(),
        )
        .with_ensemble(changed)
        .build()
        .unwrap();
        assert_ne!(context.id(), rebuilt.id());

        let invalid = CapabilityRange::new(
            CapabilityName::new("fret").unwrap(),
            CapabilityName::new("ordinal").unwrap(),
            24,
            0,
        );
        assert!(matches!(
            invalid,
            Err(ContextError::InvalidCapabilityRange { .. })
        ));
    }
}
