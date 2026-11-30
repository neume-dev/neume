//! Exact prime-lattice and ratio sonorities.

use std::cmp::Ordering;

use neume_cat::Group;
use neume_cat::instances::free_abelian::FreeAbelian;
use neume_structure::TuningRatio;

/// Ordered prime basis for one free-abelian just-intonation lattice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrimeBasis<const RANK: usize> {
    primes: [u64; RANK],
}

impl<const RANK: usize> PrimeBasis<RANK> {
    /// Construct a nonempty basis of distinct ascending primes.
    pub fn new(primes: [u64; RANK]) -> Result<Self, SpectralModelError> {
        if RANK == 0 {
            return Err(SpectralModelError::ZeroRank);
        }
        for (index, prime) in primes.iter().copied().enumerate() {
            if !is_prime(prime) {
                return Err(SpectralModelError::NonPrimeBasis {
                    index,
                    value: prime,
                });
            }
            if index > 0 && primes[index - 1] >= prime {
                return Err(SpectralModelError::NonAscendingBasis);
            }
        }
        Ok(Self { primes })
    }

    /// Ordered prime generators.
    #[must_use]
    pub const fn primes(&self) -> &[u64; RANK] {
        &self.primes
    }

    /// Convert one lattice point into its exact reduced positive ratio.
    pub fn ratio(&self, point: &FreeAbelian<RANK>) -> Result<TuningRatio, SpectralModelError> {
        let mut numerator = 1_u64;
        let mut denominator = 1_u64;
        for (prime, exponent) in self.primes.iter().zip(point.coords()) {
            let factor = checked_pow(*prime, exponent.unsigned_abs())
                .ok_or(SpectralModelError::RatioOverflow)?;
            if *exponent >= 0 {
                numerator = numerator
                    .checked_mul(factor)
                    .ok_or(SpectralModelError::RatioOverflow)?;
            } else {
                denominator = denominator
                    .checked_mul(factor)
                    .ok_or(SpectralModelError::RatioOverflow)?;
            }
        }
        TuningRatio::new(numerator, denominator)
            .map_err(|error| SpectralModelError::Tuning(error.to_string()))
    }
}

impl PrimeBasis<3> {
    /// Conventional 5-limit basis `(2, 3, 5)`.
    #[must_use]
    pub const fn five_limit() -> Self {
        Self { primes: [2, 3, 5] }
    }
}

/// Finite sonority of points in an existing free-abelian group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LatticeSonority<const RANK: usize> {
    basis: PrimeBasis<RANK>,
    points: Vec<FreeAbelian<RANK>>,
}

impl<const RANK: usize> LatticeSonority<RANK> {
    /// Construct a nonempty, duplicate-free lattice sonority.
    pub fn new(
        basis: PrimeBasis<RANK>,
        points: impl Into<Vec<FreeAbelian<RANK>>>,
    ) -> Result<Self, SpectralModelError> {
        let points = points.into();
        if points.is_empty() {
            return Err(SpectralModelError::EmptySonority);
        }
        if points
            .iter()
            .enumerate()
            .any(|(index, point)| points[..index].iter().any(|previous| previous == point))
        {
            return Err(SpectralModelError::DuplicateLatticePoint);
        }
        Ok(Self { basis, points })
    }

    /// Prime basis.
    #[must_use]
    pub const fn basis(&self) -> &PrimeBasis<RANK> {
        &self.basis
    }

    /// Lattice points in authored order.
    #[must_use]
    pub fn points(&self) -> &[FreeAbelian<RANK>] {
        &self.points
    }

    /// Translate every point through the existing group operation.
    #[must_use]
    pub fn translate(&self, interval: &FreeAbelian<RANK>) -> Self {
        Self {
            basis: self.basis.clone(),
            points: self.points.iter().map(|point| point.op(interval)).collect(),
        }
    }

    /// Realize lattice coordinates as exact ratios.
    pub fn realize(&self) -> Result<RatioSonority, SpectralModelError> {
        RatioSonority::new(
            self.points
                .iter()
                .map(|point| self.basis.ratio(point))
                .collect::<Result<Vec<_>, _>>()?,
        )
    }
}

/// Canonical finite exact-ratio sonority.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RatioSonority {
    ratios: Vec<TuningRatio>,
}

impl RatioSonority {
    /// Construct a nonempty set sorted by exact numerical ratio.
    pub fn new(ratios: impl Into<Vec<TuningRatio>>) -> Result<Self, SpectralModelError> {
        let mut ratios = ratios.into();
        if ratios.is_empty() {
            return Err(SpectralModelError::EmptySonority);
        }
        ratios.sort_by(compare_ratios);
        ratios.dedup();
        Ok(Self { ratios })
    }

    /// Canonical exact ratios.
    #[must_use]
    pub fn ratios(&self) -> &[TuningRatio] {
        &self.ratios
    }

    /// Number of sounding entities.
    #[must_use]
    pub fn len(&self) -> usize {
        self.ratios.len()
    }

    /// Whether the sonority contains no entities.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.ratios.is_empty()
    }
}

/// Invalid ratio, lattice, spectrum, approximation, or trajectory data.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SpectralModelError {
    /// A zero-rank prime lattice was requested.
    #[error("ratio lattice rank must be positive")]
    ZeroRank,
    /// One basis entry was not prime.
    #[error("basis entry {index} is not prime: {value}")]
    NonPrimeBasis {
        /// Entry index.
        index: usize,
        /// Invalid value.
        value: u64,
    },
    /// Basis entries were not strictly ascending.
    #[error("prime basis must be strictly ascending")]
    NonAscendingBasis,
    /// Exact exponentiation or multiplication exceeded `u64`.
    #[error("exact ratio exceeds the supported u64 representation")]
    RatioOverflow,
    /// A finite sonority was empty.
    #[error("ratio sonority must not be empty")]
    EmptySonority,
    /// One lattice point occurred more than once.
    #[error("lattice sonority contains a duplicate point")]
    DuplicateLatticePoint,
    /// One partial index was zero.
    #[error("spectral partial index must be positive")]
    ZeroPartialIndex,
    /// One partial index occurred more than once.
    #[error("partial spectrum contains duplicate index {0}")]
    DuplicatePartialIndex(u32),
    /// Two indexed partials shared one exact frequency ratio, which cannot be
    /// lowered to independently addressable ratio entities without an
    /// explicit merge policy.
    #[error("partial spectrum contains coincident frequency ratio {numerator}/{denominator}")]
    CoincidentPartialFrequency {
        /// Exact numerator.
        numerator: u64,
        /// Exact denominator.
        denominator: u64,
    },
    /// Existing tuning carrier rejected exact ratio data.
    #[error("invalid tuning data: {0}")]
    Tuning(String),
    /// A retuning path had no points.
    #[error("retuning trajectory must not be empty")]
    EmptyTrajectory,
    /// Retuning ticks repeated or decreased.
    #[error("retuning trajectory ticks must be strictly increasing")]
    NonMonotoneTrajectory,
    /// Retuning sonorities changed entity count.
    #[error("retuning trajectory cardinality changed from {expected} to {actual}")]
    RetuningCardinality {
        /// Expected entity count.
        expected: usize,
        /// Observed entity count.
        actual: usize,
    },
    /// Retuning path did not begin at the realized sonority.
    #[error("retuning trajectory must begin at the realized sonority")]
    RetuningOriginMismatch,
    /// Exact frequency and amplitude carriers had different cardinalities.
    #[error("spectral ratio cardinality {ratios} differs from amplitude cardinality {amplitudes}")]
    SpectralCardinality {
        /// Number of exact frequency ratios.
        ratios: usize,
        /// Number of exact amplitude ratios.
        amplitudes: usize,
    },
    /// Reference MIDI note plus a ratio left the MIDI carrier.
    #[error("ratio {numerator}/{denominator} is outside MIDI at reference note {reference}")]
    ApproximationOutsideMidi {
        /// Exact numerator.
        numerator: u64,
        /// Exact denominator.
        denominator: u64,
        /// Reference MIDI note.
        reference: u8,
    },
    /// Event timing was negative.
    #[error("ratio event timing must be nonnegative")]
    InvalidEventTiming,
    /// Realization or capability adapter rejected package data.
    #[error("spectral realization adapter failed: {0}")]
    Realization(String),
}

fn compare_ratios(left: &TuningRatio, right: &TuningRatio) -> Ordering {
    (u128::from(left.numerator()) * u128::from(right.denominator()))
        .cmp(&(u128::from(right.numerator()) * u128::from(left.denominator())))
}

fn checked_pow(mut base: u64, mut exponent: u64) -> Option<u64> {
    let mut result = 1_u64;
    while exponent > 0 {
        if exponent & 1 == 1 {
            result = result.checked_mul(base)?;
        }
        exponent >>= 1;
        if exponent > 0 {
            base = base.checked_mul(base)?;
        }
    }
    Some(result)
}

fn is_prime(value: u64) -> bool {
    if value < 2 {
        return false;
    }
    if value.is_multiple_of(2) {
        return value == 2;
    }
    let mut divisor = 3_u64;
    while divisor <= value / divisor {
        if value.is_multiple_of(divisor) {
            return false;
        }
        divisor += 2;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_limit_lattice_uses_existing_group_translation_and_exact_tuning_ratio() {
        let basis = PrimeBasis::<3>::five_limit();
        let sonority = LatticeSonority::new(
            basis,
            [
                FreeAbelian::from_coords([0, 0, 0]),
                FreeAbelian::from_coords([-2, 0, 1]),
                FreeAbelian::from_coords([-1, 1, 0]),
            ],
        )
        .unwrap();
        assert_eq!(
            sonority.realize().unwrap().ratios(),
            &[
                TuningRatio::new(1, 1).unwrap(),
                TuningRatio::new(5, 4).unwrap(),
                TuningRatio::new(3, 2).unwrap(),
            ]
        );

        let translated = sonority.translate(&FreeAbelian::from_coords([1, 0, 0]));
        assert_eq!(
            translated.realize().unwrap().ratios(),
            &[
                TuningRatio::new(2, 1).unwrap(),
                TuningRatio::new(5, 2).unwrap(),
                TuningRatio::new(3, 1).unwrap(),
            ]
        );
    }

    #[test]
    fn basis_validation_and_ratio_overflow_are_explicit() {
        assert_eq!(
            PrimeBasis::<2>::new([2, 4]),
            Err(SpectralModelError::NonPrimeBasis { index: 1, value: 4 })
        );
        let basis = PrimeBasis::<1>::new([2]).unwrap();
        assert_eq!(
            basis.ratio(&FreeAbelian::from_coords([64])),
            Err(SpectralModelError::RatioOverflow)
        );
    }
}
