//! Partial-indexed harmonic and inharmonic spectra.

use neume_structure::TuningRatio;

use crate::{RatioSonority, SpectralModelError};

/// One explicitly indexed spectral component.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpectralPartial {
    index: u32,
    frequency_ratio: TuningRatio,
    amplitude_ratio: TuningRatio,
}

impl SpectralPartial {
    /// Construct an arbitrary partial with exact frequency and amplitude
    /// ratios.
    pub fn new(
        index: u32,
        frequency_ratio: TuningRatio,
        amplitude_ratio: TuningRatio,
    ) -> Result<Self, SpectralModelError> {
        if index == 0 {
            return Err(SpectralModelError::ZeroPartialIndex);
        }
        Ok(Self {
            index,
            frequency_ratio,
            amplitude_ratio,
        })
    }

    /// Construct a harmonic partial whose frequency ratio is `index/1`.
    pub fn harmonic(index: u32, amplitude_ratio: TuningRatio) -> Result<Self, SpectralModelError> {
        Self::new(
            index,
            TuningRatio::new(u64::from(index), 1)
                .map_err(|error| SpectralModelError::Tuning(error.to_string()))?,
            amplitude_ratio,
        )
    }

    /// Stable partial index.
    #[must_use]
    pub const fn index(self) -> u32 {
        self.index
    }

    /// Frequency relative to the fundamental.
    #[must_use]
    pub const fn frequency_ratio(self) -> TuningRatio {
        self.frequency_ratio
    }

    /// Relative linear amplitude.
    #[must_use]
    pub const fn amplitude_ratio(self) -> TuningRatio {
        self.amplitude_ratio
    }
}

/// Canonical finite set of explicitly indexed partials.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartialSpectrum {
    partials: Vec<SpectralPartial>,
}

impl PartialSpectrum {
    /// Construct a nonempty spectrum sorted by stable partial index.
    pub fn new(partials: impl Into<Vec<SpectralPartial>>) -> Result<Self, SpectralModelError> {
        let mut partials = partials.into();
        if partials.is_empty() {
            return Err(SpectralModelError::EmptySonority);
        }
        partials.sort_by_key(|partial| partial.index);
        if let Some(pair) = partials
            .windows(2)
            .find(|pair| pair[0].index == pair[1].index)
        {
            return Err(SpectralModelError::DuplicatePartialIndex(pair[0].index));
        }
        Ok(Self { partials })
    }

    /// Ordered partials.
    #[must_use]
    pub fn partials(&self) -> &[SpectralPartial] {
        &self.partials
    }

    /// Project the spectrum's frequency components into an exact-ratio
    /// sonority without discarding the source spectrum.
    pub fn ratio_sonority(&self) -> Result<RatioSonority, SpectralModelError> {
        RatioSonority::new(
            self.partials
                .iter()
                .map(|partial| partial.frequency_ratio)
                .collect::<Vec<_>>(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn harmonic_and_inharmonic_partials_remain_exact() {
        let half = TuningRatio::new(1, 2).unwrap();
        let spectrum = PartialSpectrum::new([
            SpectralPartial::harmonic(1, TuningRatio::new(1, 1).unwrap()).unwrap(),
            SpectralPartial::harmonic(2, half).unwrap(),
            SpectralPartial::new(
                3,
                TuningRatio::new(21, 8).unwrap(),
                TuningRatio::new(1, 3).unwrap(),
            )
            .unwrap(),
        ])
        .unwrap();
        assert_eq!(
            spectrum.ratio_sonority().unwrap().ratios(),
            &[
                TuningRatio::new(1, 1).unwrap(),
                TuningRatio::new(2, 1).unwrap(),
                TuningRatio::new(21, 8).unwrap(),
            ]
        );
        assert_eq!(spectrum.partials()[2].amplitude_ratio().numerator(), 1);
    }

    #[test]
    fn coincident_partial_frequencies_require_an_explicit_merge_policy() {
        let spectrum = PartialSpectrum::new([
            SpectralPartial::harmonic(2, TuningRatio::new(1, 2).unwrap()).unwrap(),
            SpectralPartial::new(
                7,
                TuningRatio::new(2, 1).unwrap(),
                TuningRatio::new(1, 7).unwrap(),
            )
            .unwrap(),
        ])
        .unwrap();
        assert!(matches!(
            crate::SpectralRealizationPlan::from_spectrum(&spectrum, 60),
            Err(SpectralModelError::CoincidentPartialFrequency {
                numerator: 2,
                denominator: 1,
            })
        ));
    }
}
