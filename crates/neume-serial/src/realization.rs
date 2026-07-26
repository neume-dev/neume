//! Explicit realization targets for ordered pitch-class series.

use serde::{Deserialize, Serialize};

use crate::{OrderedSeries, SerialError};

/// One checked derivation from an authored ordered series.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SerialRowForm {
    /// Preserve the authored order and pitch classes.
    Prime,
    /// Transpose every pitch class.
    Transpose(u8),
    /// Invert every pitch class about an axis.
    Invert(u8),
    /// Multiply every pitch class by a unit modulo twelve.
    Multiply(u8),
    /// Reverse the ordered carrier.
    Retrograde,
}

impl SerialRowForm {
    /// Apply this checked form to an ordered series.
    ///
    /// # Errors
    ///
    /// Returns [`SerialRealizationError::Serial`] when multiplication uses a
    /// non-unit modulo twelve.
    pub fn apply(self, source: &OrderedSeries) -> Result<OrderedSeries, SerialRealizationError> {
        match self {
            Self::Prime => Ok(source.clone()),
            Self::Transpose(parameter) => Ok(source.transpose(parameter)),
            Self::Invert(parameter) => Ok(source.invert(parameter)),
            Self::Multiply(parameter) => source.multiply(parameter).map_err(Into::into),
            Self::Retrograde => Ok(source.retrograde()),
        }
    }

    /// Return the stable conventional row-form label.
    #[must_use]
    pub fn label(self) -> String {
        match self {
            Self::Prime => "P0".to_owned(),
            Self::Transpose(parameter) => format!("T{}", parameter % 12),
            Self::Invert(parameter) => format!("I{}", parameter % 12),
            Self::Multiply(parameter) => format!("M{}", parameter % 12),
            Self::Retrograde => "R0".to_owned(),
        }
    }

    /// Return the stable operation key.
    #[must_use]
    pub const fn operation(self) -> &'static str {
        match self {
            Self::Prime => "prime",
            Self::Transpose(_) => "transpose",
            Self::Invert(_) => "invert",
            Self::Multiply(_) => "multiply",
            Self::Retrograde => "retrograde",
        }
    }

    /// Return the operation parameter when one exists.
    #[must_use]
    pub const fn parameter(self) -> Option<u8> {
        match self {
            Self::Transpose(parameter) | Self::Invert(parameter) | Self::Multiply(parameter) => {
                Some(parameter)
            }
            Self::Prime | Self::Retrograde => None,
        }
    }
}

/// Authored register references used to realize ordered pitch classes.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SerialPitchTarget {
    references: Vec<u8>,
}

impl SerialPitchTarget {
    /// Construct a finite register path.
    ///
    /// # Errors
    ///
    /// Returns [`SerialRealizationError::EmptyPitchTarget`] for no positions.
    pub fn new(references: impl Into<Vec<u8>>) -> Result<Self, SerialRealizationError> {
        let references = references.into();
        if references.is_empty() {
            return Err(SerialRealizationError::EmptyPitchTarget);
        }
        if references.iter().any(|reference| *reference > 127) {
            return Err(SerialRealizationError::PitchReferenceOutOfRange);
        }
        Ok(Self { references })
    }

    /// Return the authored register references.
    #[must_use]
    pub fn references(&self) -> &[u8] {
        &self.references
    }

    /// Realize one pitch class near one authored reference.
    #[must_use]
    pub fn realize_pitch(&self, position: usize, pitch_class: u8) -> Option<u8> {
        let reference = *self.references.get(position)?;
        let octave_base = reference - reference % 12;
        let base = i16::from(octave_base) + i16::from(pitch_class);
        [-12_i16, 0, 12]
            .into_iter()
            .map(|offset| base + offset)
            .filter_map(|pitch| u8::try_from(pitch).ok().filter(|pitch| *pitch <= 127))
            .min_by_key(|pitch| u8::abs_diff(*pitch, reference))
    }
}

/// Explicit onset, duration, and velocity target for every ordered position.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SerialRhythmTarget {
    onsets: Vec<i64>,
    durations: Vec<i64>,
    velocities: Vec<u8>,
}

impl SerialRhythmTarget {
    /// Construct a checked event-level rhythm target.
    ///
    /// # Errors
    ///
    /// Returns a typed diagnostic for empty, mismatched, negative, zero
    /// duration, or zero velocity data.
    pub fn new(
        onsets: impl Into<Vec<i64>>,
        durations: impl Into<Vec<i64>>,
        velocities: impl Into<Vec<u8>>,
    ) -> Result<Self, SerialRealizationError> {
        let onsets = onsets.into();
        let durations = durations.into();
        let velocities = velocities.into();
        if onsets.is_empty() {
            return Err(SerialRealizationError::EmptyRhythmTarget);
        }
        if onsets.len() != durations.len() || onsets.len() != velocities.len() {
            return Err(SerialRealizationError::TargetLengthMismatch {
                pitches: onsets.len(),
                onsets: onsets.len(),
                durations: durations.len(),
                velocities: velocities.len(),
            });
        }
        if onsets.iter().any(|onset| *onset < 0) {
            return Err(SerialRealizationError::NegativeOnset);
        }
        if onsets.windows(2).any(|pair| pair[0] >= pair[1]) {
            return Err(SerialRealizationError::UnorderedOnsets);
        }
        if durations.iter().any(|duration| *duration <= 0) {
            return Err(SerialRealizationError::NonPositiveDuration);
        }
        if velocities.contains(&0) {
            return Err(SerialRealizationError::ZeroVelocity);
        }
        if velocities.iter().any(|velocity| *velocity > 127) {
            return Err(SerialRealizationError::VelocityOutOfRange);
        }
        Ok(Self {
            onsets,
            durations,
            velocities,
        })
    }

    /// Return event onsets in ticks.
    #[must_use]
    pub fn onsets(&self) -> &[i64] {
        &self.onsets
    }

    /// Return event durations in ticks.
    #[must_use]
    pub fn durations(&self) -> &[i64] {
        &self.durations
    }

    /// Return MIDI velocities.
    #[must_use]
    pub fn velocities(&self) -> &[u8] {
        &self.velocities
    }
}

/// Complete opt-in ordered-series realization request.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SerialRealizationPlan {
    source: OrderedSeries,
    form: SerialRowForm,
    series: OrderedSeries,
    partitions: Vec<usize>,
    pitch: SerialPitchTarget,
    rhythm: SerialRhythmTarget,
}

impl SerialRealizationPlan {
    /// Construct and verify one explicit serial realization plan.
    ///
    /// # Errors
    ///
    /// Returns a typed diagnostic unless the supplied derived series matches
    /// the declared source and row form, all targets cover the ordered
    /// carrier exactly, and the positive partition sizes sum to its length.
    pub fn new(
        source: OrderedSeries,
        form: SerialRowForm,
        series: OrderedSeries,
        partitions: impl Into<Vec<usize>>,
        pitch: SerialPitchTarget,
        rhythm: SerialRhythmTarget,
    ) -> Result<Self, SerialRealizationError> {
        let expected = form.apply(&source)?;
        if series != expected {
            return Err(SerialRealizationError::IncorrectDerivedSeries { form: form.label() });
        }
        let len = series.len();
        let partitions = partitions.into();
        if partitions.is_empty()
            || partitions.contains(&0)
            || partitions.iter().sum::<usize>() != len
        {
            return Err(SerialRealizationError::InvalidPartition {
                positions: len,
                partitions,
            });
        }
        if pitch.references().len() != len
            || rhythm.onsets().len() != len
            || rhythm.durations().len() != len
            || rhythm.velocities().len() != len
        {
            return Err(SerialRealizationError::TargetLengthMismatch {
                pitches: pitch.references().len(),
                onsets: rhythm.onsets().len(),
                durations: rhythm.durations().len(),
                velocities: rhythm.velocities().len(),
            });
        }
        Ok(Self {
            source,
            form,
            series,
            partitions,
            pitch,
            rhythm,
        })
    }

    /// Return the authored source series.
    #[must_use]
    pub const fn source(&self) -> &OrderedSeries {
        &self.source
    }

    /// Return the checked row form.
    #[must_use]
    pub const fn form(&self) -> SerialRowForm {
        self.form
    }

    /// Return the derived ordered carrier sent to realization.
    #[must_use]
    pub const fn series(&self) -> &OrderedSeries {
        &self.series
    }

    /// Return the explicit consecutive partition sizes.
    #[must_use]
    pub fn partitions(&self) -> &[usize] {
        &self.partitions
    }

    /// Return the explicit pitch target.
    #[must_use]
    pub const fn pitch_target(&self) -> &SerialPitchTarget {
        &self.pitch
    }

    /// Return the explicit rhythm target.
    #[must_use]
    pub const fn rhythm_target(&self) -> &SerialRhythmTarget {
        &self.rhythm
    }
}

/// Invalid explicit serial realization data.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SerialRealizationError {
    /// The register path was empty.
    #[error("a serial pitch target must contain at least one reference")]
    EmptyPitchTarget,
    /// At least one register reference exceeded the MIDI range.
    #[error("serial pitch references must be in 0..128")]
    PitchReferenceOutOfRange,
    /// The rhythm target was empty.
    #[error("a serial rhythm target must contain at least one event")]
    EmptyRhythmTarget,
    /// Target arrays do not cover the same number of ordered positions.
    #[error(
        "serial target lengths differ: pitches={pitches}, onsets={onsets}, durations={durations}, velocities={velocities}"
    )]
    TargetLengthMismatch {
        /// Register references.
        pitches: usize,
        /// Onsets.
        onsets: usize,
        /// Durations.
        durations: usize,
        /// Velocities.
        velocities: usize,
    },
    /// At least one onset was negative.
    #[error("serial rhythm onsets must be nonnegative")]
    NegativeOnset,
    /// Ordered positions did not have strictly increasing onsets.
    #[error("serial rhythm onsets must increase strictly with ordered position")]
    UnorderedOnsets,
    /// At least one duration was zero or negative.
    #[error("serial rhythm durations must be positive")]
    NonPositiveDuration,
    /// At least one velocity was zero.
    #[error("serial rhythm velocities must be nonzero")]
    ZeroVelocity,
    /// At least one velocity exceeded the MIDI range.
    #[error("serial rhythm velocities must be in 1..128")]
    VelocityOutOfRange,
    /// A claimed row form did not produce the supplied series.
    #[error("the supplied derived series does not match declared row form {form}")]
    IncorrectDerivedSeries {
        /// Stable row-form label.
        form: String,
    },
    /// Partitions were empty, contained zero, or did not cover the row.
    #[error("serial partition {partitions:?} does not cover exactly {positions} ordered positions")]
    InvalidPartition {
        /// Ordered positions.
        positions: usize,
        /// Supplied partition sizes.
        partitions: Vec<usize>,
    },
    /// The underlying serial operation failed.
    #[error(transparent)]
    Serial(#[from] SerialError),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_checks_derivation_targets_and_partition() {
        let source = OrderedSeries::try_new([0, 1, 4, 2]).unwrap();
        let form = SerialRowForm::Retrograde;
        let series = form.apply(&source).unwrap();
        let plan = SerialRealizationPlan::new(
            source,
            form,
            series,
            [2, 2],
            SerialPitchTarget::new([60, 64, 67, 72]).unwrap(),
            SerialRhythmTarget::new([0, 240, 600, 960], [180, 300, 180, 420], [84, 70, 90, 76])
                .unwrap(),
        )
        .unwrap();
        assert_eq!(plan.form().label(), "R0");
        assert_eq!(plan.partitions(), &[2, 2]);
        assert_eq!(plan.series().pitch_classes(), &[2, 4, 1, 0]);
    }

    #[test]
    fn ordered_carrier_cannot_be_replaced_by_membership() {
        let source = OrderedSeries::try_new([0, 1, 4, 2]).unwrap();
        let wrong = OrderedSeries::try_new([0, 1, 2, 4]).unwrap();
        let error = SerialRealizationPlan::new(
            source,
            SerialRowForm::Prime,
            wrong,
            [4],
            SerialPitchTarget::new([60, 61, 62, 64]).unwrap(),
            SerialRhythmTarget::new([0, 240, 480, 720], [180; 4], [80; 4]).unwrap(),
        )
        .unwrap_err();
        assert!(matches!(
            error,
            SerialRealizationError::IncorrectDerivedSeries { .. }
        ));
    }
}
