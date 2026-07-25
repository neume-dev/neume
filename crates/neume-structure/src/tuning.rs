//! Theory-neutral tuning references without MIDI assumptions.

use serde::{Deserialize, Serialize};

use crate::reference::{ReferenceError, validate_reference};

/// Invalid tuning data.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum TuningError {
    /// A frequency was zero, negative, infinite, or NaN.
    #[error("frequency must be finite and positive, got {hz}")]
    InvalidFrequency {
        /// Invalid frequency in hertz.
        hz: f64,
    },
    /// A frequency ratio had a zero numerator or denominator.
    #[error("frequency ratio must have positive numerator and denominator")]
    InvalidRatio,
    /// An equal division had no divisions.
    #[error("equal division count must be positive")]
    ZeroDivisions,
    /// A ratio or frequency collection was empty.
    #[error("{kind} tuning must contain at least one entry")]
    EmptyCollection {
        /// Collection kind.
        kind: &'static str,
    },
    /// A stable tuning reference was invalid.
    #[error(transparent)]
    Reference(#[from] ReferenceError),
}

/// A validated positive finite frequency in hertz.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "f64", into = "f64")]
pub struct Frequency(f64);

impl Frequency {
    /// Construct a positive finite frequency.
    ///
    /// # Errors
    ///
    /// Returns [`TuningError::InvalidFrequency`] for zero, negative, infinite,
    /// or NaN input.
    pub fn new(hz: f64) -> Result<Self, TuningError> {
        if hz.is_finite() && hz > 0.0 {
            Ok(Self(hz))
        } else {
            Err(TuningError::InvalidFrequency { hz })
        }
    }

    /// Return the frequency in hertz.
    #[must_use]
    pub const fn hz(self) -> f64 {
        self.0
    }
}

impl TryFrom<f64> for Frequency {
    type Error = TuningError;

    fn try_from(value: f64) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<Frequency> for f64 {
    fn from(value: Frequency) -> Self {
        value.0
    }
}

/// A reduced positive frequency ratio.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "TuningRatioWire", into = "TuningRatioWire")]
pub struct TuningRatio {
    numerator: u64,
    denominator: u64,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct TuningRatioWire {
    numerator: u64,
    denominator: u64,
}

impl TuningRatio {
    /// Construct and reduce a positive ratio.
    ///
    /// # Errors
    ///
    /// Returns [`TuningError::InvalidRatio`] when either term is zero.
    pub fn new(numerator: u64, denominator: u64) -> Result<Self, TuningError> {
        if numerator == 0 || denominator == 0 {
            return Err(TuningError::InvalidRatio);
        }
        let divisor = gcd(numerator, denominator);
        Ok(Self {
            numerator: numerator / divisor,
            denominator: denominator / divisor,
        })
    }

    /// Return the reduced numerator.
    #[must_use]
    pub const fn numerator(self) -> u64 {
        self.numerator
    }

    /// Return the reduced denominator.
    #[must_use]
    pub const fn denominator(self) -> u64 {
        self.denominator
    }
}

const fn gcd(mut left: u64, mut right: u64) -> u64 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left
}

impl From<TuningRatio> for TuningRatioWire {
    fn from(value: TuningRatio) -> Self {
        Self {
            numerator: value.numerator,
            denominator: value.denominator,
        }
    }
}

impl TryFrom<TuningRatioWire> for TuningRatio {
    type Error = TuningError;

    fn try_from(value: TuningRatioWire) -> Result<Self, Self::Error> {
        Self::new(value.numerator, value.denominator)
    }
}

/// A named frequency anchor independent of note-number systems.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "FrequencyReferenceWire", into = "FrequencyReferenceWire")]
pub struct FrequencyReference {
    label: String,
    frequency: Frequency,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct FrequencyReferenceWire {
    label: String,
    frequency: Frequency,
}

impl FrequencyReference {
    /// Construct a labelled frequency reference.
    ///
    /// # Errors
    ///
    /// Returns [`ReferenceError`] through [`TuningError`] for an invalid label.
    pub fn new(label: impl Into<String>, frequency: Frequency) -> Result<Self, TuningError> {
        Ok(Self {
            label: validate_reference("frequency reference label", label)?,
            frequency,
        })
    }

    /// Return the stable anchor label.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Return the anchor frequency.
    #[must_use]
    pub const fn frequency(&self) -> Frequency {
        self.frequency
    }
}

impl From<FrequencyReference> for FrequencyReferenceWire {
    fn from(value: FrequencyReference) -> Self {
        Self {
            label: value.label,
            frequency: value.frequency,
        }
    }
}

impl TryFrom<FrequencyReferenceWire> for FrequencyReference {
    type Error = TuningError;

    fn try_from(value: FrequencyReferenceWire) -> Result<Self, Self::Error> {
        Self::new(value.label, value.frequency)
    }
}

/// Equal division of an arbitrary positive period ratio.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "EqualDivisionWire", into = "EqualDivisionWire")]
pub struct EqualDivisionTuning {
    divisions: u32,
    period: TuningRatio,
    anchor: Option<FrequencyReference>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct EqualDivisionWire {
    divisions: u32,
    period: TuningRatio,
    anchor: Option<FrequencyReference>,
}

impl EqualDivisionTuning {
    /// Construct an equal division of `period`.
    ///
    /// The familiar 12-TET case is `divisions = 12`, `period = 2/1`. Other
    /// EDOs and non-octave equal divisions use the same carrier.
    ///
    /// # Errors
    ///
    /// Returns [`TuningError::ZeroDivisions`] for zero divisions.
    pub fn new(
        divisions: u32,
        period: TuningRatio,
        anchor: Option<FrequencyReference>,
    ) -> Result<Self, TuningError> {
        if divisions == 0 {
            return Err(TuningError::ZeroDivisions);
        }
        Ok(Self {
            divisions,
            period,
            anchor,
        })
    }

    /// Return the number of equal divisions.
    #[must_use]
    pub const fn divisions(&self) -> u32 {
        self.divisions
    }

    /// Return the repeated period ratio.
    #[must_use]
    pub const fn period(&self) -> TuningRatio {
        self.period
    }

    /// Return the optional absolute frequency anchor.
    #[must_use]
    pub const fn anchor(&self) -> Option<&FrequencyReference> {
        self.anchor.as_ref()
    }
}

impl From<EqualDivisionTuning> for EqualDivisionWire {
    fn from(value: EqualDivisionTuning) -> Self {
        Self {
            divisions: value.divisions,
            period: value.period,
            anchor: value.anchor,
        }
    }
}

impl TryFrom<EqualDivisionWire> for EqualDivisionTuning {
    type Error = TuningError;

    fn try_from(value: EqualDivisionWire) -> Result<Self, Self::Error> {
        Self::new(value.divisions, value.period, value.anchor)
    }
}

/// Ordered arbitrary ratio tuning.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RatioTuningWire", into = "RatioTuningWire")]
pub struct RatioTuning {
    ratios: Vec<TuningRatio>,
    period: Option<TuningRatio>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct RatioTuningWire {
    ratios: Vec<TuningRatio>,
    period: Option<TuningRatio>,
}

impl RatioTuning {
    /// Construct an ordered ratio tuning with an optional repeating period.
    ///
    /// # Errors
    ///
    /// Returns [`TuningError::EmptyCollection`] when `ratios` is empty.
    pub fn new(
        ratios: impl Into<Vec<TuningRatio>>,
        period: Option<TuningRatio>,
    ) -> Result<Self, TuningError> {
        let ratios = ratios.into();
        if ratios.is_empty() {
            return Err(TuningError::EmptyCollection { kind: "ratio" });
        }
        Ok(Self { ratios, period })
    }

    /// Return the ordered tuning ratios.
    #[must_use]
    pub fn ratios(&self) -> &[TuningRatio] {
        &self.ratios
    }

    /// Return the optional repeating period.
    #[must_use]
    pub const fn period(&self) -> Option<TuningRatio> {
        self.period
    }
}

impl From<RatioTuning> for RatioTuningWire {
    fn from(value: RatioTuning) -> Self {
        Self {
            ratios: value.ratios,
            period: value.period,
        }
    }
}

impl TryFrom<RatioTuningWire> for RatioTuning {
    type Error = TuningError;

    fn try_from(value: RatioTuningWire) -> Result<Self, Self::Error> {
        Self::new(value.ratios, value.period)
    }
}

/// Ordered arbitrary absolute-frequency tuning.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "FrequencyTuningWire", into = "FrequencyTuningWire")]
pub struct FrequencyTuning {
    frequencies: Vec<FrequencyReference>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct FrequencyTuningWire {
    frequencies: Vec<FrequencyReference>,
}

impl FrequencyTuning {
    /// Construct an ordered frequency tuning.
    ///
    /// # Errors
    ///
    /// Returns [`TuningError::EmptyCollection`] when `frequencies` is empty.
    pub fn new(frequencies: impl Into<Vec<FrequencyReference>>) -> Result<Self, TuningError> {
        let frequencies = frequencies.into();
        if frequencies.is_empty() {
            return Err(TuningError::EmptyCollection { kind: "frequency" });
        }
        Ok(Self { frequencies })
    }

    /// Return the ordered frequency references.
    #[must_use]
    pub fn frequencies(&self) -> &[FrequencyReference] {
        &self.frequencies
    }
}

impl From<FrequencyTuning> for FrequencyTuningWire {
    fn from(value: FrequencyTuning) -> Self {
        Self {
            frequencies: value.frequencies,
        }
    }
}

impl TryFrom<FrequencyTuningWire> for FrequencyTuning {
    type Error = TuningError;

    fn try_from(value: FrequencyTuningWire) -> Result<Self, Self::Error> {
        Self::new(value.frequencies)
    }
}

/// Stable reference to tuning data owned by a package or external catalog.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "NamedTuningWire", into = "NamedTuningWire")]
pub struct NamedTuningRef {
    key: String,
    revision: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct NamedTuningWire {
    key: String,
    revision: String,
}

impl NamedTuningRef {
    /// Construct a named tuning reference.
    ///
    /// # Errors
    ///
    /// Returns [`ReferenceError`] through [`TuningError`] for invalid text.
    pub fn new(key: impl Into<String>, revision: impl Into<String>) -> Result<Self, TuningError> {
        Ok(Self {
            key: validate_reference("tuning key", key)?,
            revision: validate_reference("tuning revision", revision)?,
        })
    }

    /// Return the stable tuning key.
    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }

    /// Return the tuning revision.
    #[must_use]
    pub fn revision(&self) -> &str {
        &self.revision
    }
}

impl From<NamedTuningRef> for NamedTuningWire {
    fn from(value: NamedTuningRef) -> Self {
        Self {
            key: value.key,
            revision: value.revision,
        }
    }
}

impl TryFrom<NamedTuningWire> for NamedTuningRef {
    type Error = TuningError;

    fn try_from(value: NamedTuningWire) -> Result<Self, Self::Error> {
        Self::new(value.key, value.revision)
    }
}

/// Tuning selected by a musical context.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TuningReference {
    /// Equal division of an arbitrary period.
    EqualDivision(EqualDivisionTuning),
    /// Ordered exact frequency ratios.
    Ratios(RatioTuning),
    /// Ordered absolute frequencies.
    Frequencies(FrequencyTuning),
    /// Stable external or package-owned tuning reference.
    Named(NamedTuningRef),
}
