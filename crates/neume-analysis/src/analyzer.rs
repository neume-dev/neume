//! Analyzer contracts, feature-space declarations, and registry.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use neume_core::{CycleForm, Meter, MeterSpec as CoreMeterSpec, MidiEvent, Pattern, Ticks};
use neume_features::Metric;
use serde::{Deserialize, Serialize};

use crate::builtins::{
    Contour, Density, IcVector, PcHistogram, Syncopation, VoiceLeadingSmoothness,
};

/// One of neume's nine independent feature axes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    /// Pitch organization and interval content.
    Pitch,
    /// Onset, duration, meter, and density.
    Rhythm,
    /// Microtiming and performance feel.
    Groove,
    /// Local recurring shapes and contours.
    Motif,
    /// Large-scale organization.
    Form,
    /// Continuous or discrete control behavior.
    Control,
    /// Spatial placement and motion.
    Space,
    /// Spectral and synthesis behavior.
    Timbre,
    /// Relations among simultaneous voices.
    Interaction,
}

/// A checkable transformation law declared by a feature space.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Symmetry {
    /// Whole-cycle time shifts leave the feature vector unchanged.
    ShiftInvariant,
    /// Chromatic transposition leaves the feature vector unchanged.
    TransposeInvariant,
    /// Transposition cyclically permutes vector bins.
    TransposeEquivariant {
        /// Number of bins in the cyclic pitch-class carrier.
        modulus: u32,
    },
}

/// Metadata describing one analyzer codomain.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FeatureSpace {
    /// Stable registry-facing name.
    pub name: String,
    /// Descriptive neume feature axis populated by this projection.
    pub axis: Axis,
    /// Number of scalar coordinates.
    pub dims: usize,
    /// Distance structure appropriate for values in this space.
    pub metric: Metric,
    /// Equivariance and invariance claims certified by the law harness.
    pub symmetries: Vec<Symmetry>,
}

/// A concrete point in a named [`FeatureSpace`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FeatureVec {
    /// Feature-space name.
    pub space: String,
    /// Coordinates in the space's declared order.
    pub values: Vec<f64>,
}

impl FeatureVec {
    /// Construct a feature vector.
    #[must_use]
    pub fn new(space: impl Into<String>, values: Vec<f64>) -> Self {
        Self {
            space: space.into(),
            values,
        }
    }
}

/// Meter data used by metric analyzers.
///
/// The core [`CoreMeterSpec`] remains the authoritative bar or cycle
/// description. `subdivision_depth` adds the analysis resolution: depth zero
/// observes pulses only, depth one observes halves of each pulse, and so on.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MeterSpec {
    /// Authoritative simple or grouped cycle.
    pub meter: CoreMeterSpec,
    /// Binary subdivision levels below each pulse.
    pub subdivision_depth: u8,
}

impl MeterSpec {
    /// Largest supported binary subdivision depth.
    pub const MAX_SUBDIVISION_DEPTH: u8 = 16;

    /// Construct a validated analysis meter.
    ///
    /// # Errors
    ///
    /// Returns an error for a zero PPQ-independent meter component, an invalid
    /// cycle, or a subdivision depth above
    /// [`MAX_SUBDIVISION_DEPTH`](Self::MAX_SUBDIVISION_DEPTH).
    pub fn new(meter: CoreMeterSpec, subdivision_depth: u8) -> Result<Self, AnalysisError> {
        if subdivision_depth > Self::MAX_SUBDIVISION_DEPTH {
            return Err(AnalysisError::SubdivisionDepth {
                depth: subdivision_depth,
                max: Self::MAX_SUBDIVISION_DEPTH,
            });
        }
        if let CoreMeterSpec::Simple(simple) = &meter
            && (simple.beats_per_bar == 0 || simple.beat_unit == 0)
        {
            return Err(AnalysisError::InvalidMeter);
        }
        Ok(Self {
            meter,
            subdivision_depth,
        })
    }

    /// Construct a simple time signature with binary analysis subdivisions.
    pub fn simple(
        beats_per_bar: u32,
        beat_unit: u32,
        subdivision_depth: u8,
    ) -> Result<Self, AnalysisError> {
        Self::new(
            CoreMeterSpec::Simple(Meter::new(beats_per_bar, beat_unit)),
            subdivision_depth,
        )
    }

    /// Construct an analysis meter from a validated grouped cycle.
    pub fn cycle(cycle: CycleForm, subdivision_depth: u8) -> Result<Self, AnalysisError> {
        Self::new(CoreMeterSpec::Cycle(cycle), subdivision_depth)
    }

    /// Resolve the authoritative cycle at the context's PPQ.
    #[must_use]
    pub fn cycle_form(&self, ppq: u32) -> Option<CycleForm> {
        match &self.meter {
            CoreMeterSpec::Simple(meter) => meter.try_to_cycle_at_ppq(ppq).ok(),
            CoreMeterSpec::Cycle(cycle) => Some(cycle.clone()),
        }
    }

    /// Length of one bar or cycle at `ppq`.
    #[must_use]
    pub fn cycle_ticks(&self, ppq: u32) -> Option<Ticks> {
        self.cycle_form(ppq).map(|cycle| cycle.cycle_ticks())
    }
}

impl Default for MeterSpec {
    fn default() -> Self {
        Self {
            meter: CoreMeterSpec::Simple(Meter::standard()),
            subdivision_depth: 2,
        }
    }
}

/// Shared context supplied to every analyzer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalysisCtx {
    /// Pulses per quarter note.
    pub ppq: u32,
    /// Pitch-class modulus used by pitch analyzers and law actions.
    pub edo: u32,
    /// Meter and metric-grid resolution.
    pub meter: MeterSpec,
}

impl AnalysisCtx {
    /// Largest supported equal division of the octave.
    ///
    /// The bound keeps analyzer dimensions and law-battery group enumeration
    /// practical for contexts created through [`Self::new`].
    pub const MAX_EDO: u32 = 4_096;

    /// Construct a validated context.
    ///
    /// # Errors
    ///
    /// Returns an error when PPQ or EDO is zero, or when the meter cannot be
    /// realized at the requested PPQ.
    pub fn new(ppq: u32, edo: u32, meter: MeterSpec) -> Result<Self, AnalysisError> {
        if ppq == 0 {
            return Err(AnalysisError::ZeroPpq);
        }
        if edo == 0 {
            return Err(AnalysisError::ZeroEdo);
        }
        if edo > Self::MAX_EDO {
            return Err(AnalysisError::EdoTooLarge {
                edo,
                max: Self::MAX_EDO,
            });
        }
        if meter.cycle_form(ppq).is_none() {
            return Err(AnalysisError::InvalidMeter);
        }
        Ok(Self { ppq, edo, meter })
    }

    /// Standard 12-EDO, 4/4 analysis context at neume's default PPQ.
    #[must_use]
    pub fn standard() -> Self {
        Self {
            ppq: neume_core::PPQ as u32,
            edo: 12,
            meter: MeterSpec::default(),
        }
    }
}

impl Default for AnalysisCtx {
    fn default() -> Self {
        Self::standard()
    }
}

/// Invalid analyzer or context configuration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnalysisError {
    /// An EDO carrier must contain at least one pitch class.
    ZeroEdo,
    /// The requested EDO would create an impractically large feature space.
    EdoTooLarge {
        /// Requested EDO.
        edo: u32,
        /// Maximum accepted EDO.
        max: u32,
    },
    /// PPQ must be positive.
    ZeroPpq,
    /// The meter cannot produce a positive, representable cycle.
    InvalidMeter,
    /// The binary metric grid is too deep to represent safely.
    SubdivisionDepth {
        /// Requested depth.
        depth: u8,
        /// Maximum accepted depth.
        max: u8,
    },
}

impl fmt::Display for AnalysisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroEdo => f.write_str("analysis EDO must be positive"),
            Self::EdoTooLarge { edo, max } => {
                write!(f, "analysis EDO {edo} exceeds maximum {max}")
            }
            Self::ZeroPpq => f.write_str("analysis PPQ must be positive"),
            Self::InvalidMeter => f.write_str("analysis meter is invalid at this PPQ"),
            Self::SubdivisionDepth { depth, max } => {
                write!(
                    f,
                    "analysis subdivision depth {depth} exceeds maximum {max}"
                )
            }
        }
    }
}

impl std::error::Error for AnalysisError {}

/// A registered catamorphic projection from MIDI events into a feature space.
pub trait Analyzer: Send + Sync {
    /// Stable registry key.
    fn name(&self) -> &str;

    /// Declared codomain and its laws.
    fn space(&self) -> FeatureSpace;

    /// Analyze one finite pattern.
    fn analyze(&self, pattern: &Pattern<MidiEvent>, ctx: &AnalysisCtx) -> FeatureVec;
}

/// Deterministically ordered registry of analyzers.
#[derive(Default)]
pub struct AnalyzerRegistry {
    analyzers: BTreeMap<String, Arc<dyn Analyzer>>,
}

impl AnalyzerRegistry {
    /// Construct an empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Construct the six built-ins for 12-EDO pitch spaces.
    #[must_use]
    pub fn default_registry() -> Self {
        Self::for_edo(12).expect("12-EDO is a valid analysis carrier")
    }

    /// Construct the six built-ins for a validated analysis context.
    ///
    /// # Errors
    ///
    /// Returns an error when the context's EDO is outside the supported
    /// analyzer range.
    pub fn for_context(ctx: &AnalysisCtx) -> Result<Self, AnalysisError> {
        Self::for_edo(ctx.edo)
    }

    /// Construct the six built-ins for a requested EDO.
    ///
    /// # Errors
    ///
    /// Returns an error when `edo` is outside the supported analyzer range.
    pub fn for_edo(edo: u32) -> Result<Self, AnalysisError> {
        let mut registry = Self::new();
        registry.insert(Arc::new(PcHistogram::new(edo)?));
        registry.insert(Arc::new(IcVector::new(edo)?));
        registry.insert(Arc::new(Syncopation));
        registry.insert(Arc::new(Contour));
        registry.insert(Arc::new(Density));
        registry.insert(Arc::new(VoiceLeadingSmoothness));
        Ok(registry)
    }

    /// Register an analyzer, replacing any analyzer with the same name.
    pub fn insert(&mut self, analyzer: Arc<dyn Analyzer>) {
        self.analyzers.insert(analyzer.name().to_owned(), analyzer);
    }

    /// Look up an analyzer by name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Arc<dyn Analyzer>> {
        self.analyzers.get(name)
    }

    /// Registered names in lexical order.
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        self.analyzers.keys().cloned().collect()
    }

    /// Number of registered analyzers.
    #[must_use]
    pub fn len(&self) -> usize {
        self.analyzers.len()
    }

    /// Whether the registry has no analyzers.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.analyzers.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use neume_core::MidiEvent;

    use super::*;

    fn triad() -> Pattern<MidiEvent> {
        Pattern::from_events(
            [
                MidiEvent::new(0, 480, 60, 100, 0).unwrap(),
                MidiEvent::new(480, 480, 64, 100, 0).unwrap(),
                MidiEvent::new(960, 480, 67, 100, 0).unwrap(),
            ],
            "triad",
        )
    }

    #[test]
    fn default_registry_contains_every_builtin() {
        assert_eq!(
            AnalyzerRegistry::default_registry().names(),
            [
                "contour",
                "density",
                "ic_vector",
                "pc_histogram",
                "syncopation",
                "voice_leading_smoothness",
            ]
        );
    }

    #[test]
    fn feature_vectors_round_trip_for_every_builtin() {
        let context = AnalysisCtx::standard();
        for name in AnalyzerRegistry::default_registry().names() {
            let registry = AnalyzerRegistry::default_registry();
            let feature = registry.get(&name).unwrap().analyze(&triad(), &context);
            let encoded = serde_json::to_string(&feature).unwrap();
            let decoded: FeatureVec = serde_json::from_str(&encoded).unwrap();
            assert_eq!(decoded, feature, "{name}");
        }
    }

    #[test]
    fn context_rejects_zero_dimensions() {
        assert_eq!(
            AnalysisCtx::new(0, 12, MeterSpec::default()),
            Err(AnalysisError::ZeroPpq)
        );
        assert_eq!(
            AnalysisCtx::new(480, 0, MeterSpec::default()),
            Err(AnalysisError::ZeroEdo)
        );
        assert_eq!(
            AnalysisCtx::new(480, AnalysisCtx::MAX_EDO + 1, MeterSpec::default()),
            Err(AnalysisError::EdoTooLarge {
                edo: AnalysisCtx::MAX_EDO + 1,
                max: AnalysisCtx::MAX_EDO,
            })
        );
    }
}
