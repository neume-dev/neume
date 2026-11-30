//! Xenakis residue-class sieves and stochastic conditioning.
//!
//! A [`Sieve`] denotes a purely periodic subset of the integers. Its
//! [`Sieve::normal_form`] is a reduced bitset over the least semantic period,
//! so differently written expressions have a canonical, decidable denotation.
//! Boolean operations combine operands over their shared least-common-multiple
//! period before reducing the result.

use std::fmt;
use std::ops::{BitAnd, BitOr, Not};

use panproto_gat::ModelValue;

use crate::instances::zn::Zn;
use crate::{Group, GroupAction};
use neume_core::{TickRange, Ticks};

/// Largest period materialized by [`Sieve::try_normal_form`].
///
/// Membership testing remains exact for sieves with larger periods. The bound
/// prevents an untrusted expression from requesting a multi-gigabyte bitset.
pub const MAX_NORMAL_PERIOD: u64 = 1_048_576;

/// Failure to construct or materialize a sieve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SieveError {
    /// A residue class was given modulus zero.
    ZeroModulus,
    /// The least common multiple of the expression's moduli exceeds `u64`.
    PeriodOverflow,
    /// A normal form would exceed [`MAX_NORMAL_PERIOD`].
    PeriodTooLarge {
        /// The period requested by the expression.
        period: u64,
        /// The configured materialization limit.
        limit: u64,
    },
}

impl fmt::Display for SieveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroModulus => f.write_str("a residue class modulus must be positive"),
            Self::PeriodOverflow => f.write_str("sieve period exceeds u64"),
            Self::PeriodTooLarge { period, limit } => {
                write!(
                    f,
                    "sieve period {period} exceeds materialization limit {limit}"
                )
            }
        }
    }
}

impl std::error::Error for SieveError {}

/// One congruence class `{ n | n = shift (mod modulus) }`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Residue {
    modulus: u32,
    shift: u32,
}

impl Residue {
    /// Construct a residue class, reducing `shift` modulo `modulus`.
    ///
    /// # Errors
    ///
    /// Returns [`SieveError::ZeroModulus`] when `modulus == 0`.
    pub const fn new(modulus: u32, shift: u32) -> Result<Self, SieveError> {
        if modulus == 0 {
            Err(SieveError::ZeroModulus)
        } else {
            Ok(Self {
                modulus,
                shift: shift % modulus,
            })
        }
    }

    /// The positive class modulus.
    #[must_use]
    pub const fn modulus(self) -> u32 {
        self.modulus
    }

    /// The canonical representative in `[0, modulus)`.
    #[must_use]
    pub const fn shift(self) -> u32 {
        self.shift
    }

    /// Whether this class contains the signed integer `n`.
    #[must_use]
    pub fn contains(self, n: i64) -> bool {
        n.rem_euclid(i64::from(self.modulus)) == i64::from(self.shift)
    }
}

/// A Boolean expression over integer residue classes.
#[derive(Clone, Debug)]
pub enum Sieve {
    /// A single residue class.
    Class(Residue),
    /// Set union.
    Union(Box<Self>, Box<Self>),
    /// Set intersection.
    Inter(Box<Self>, Box<Self>),
    /// Set complement in the integer universe.
    Compl(Box<Self>),
    /// The empty set.
    Empty,
    /// The full integer set.
    Full,
}

impl Sieve {
    /// Construct a single residue-class sieve.
    ///
    /// # Errors
    ///
    /// Returns [`SieveError::ZeroModulus`] when `modulus == 0`.
    pub const fn class(modulus: u32, shift: u32) -> Result<Self, SieveError> {
        match Residue::new(modulus, shift) {
            Ok(residue) => Ok(Self::Class(residue)),
            Err(error) => Err(error),
        }
    }

    /// Form the union of two sieve expressions.
    #[must_use]
    pub fn union(self, other: Self) -> Self {
        Self::Union(Box::new(self), Box::new(other))
    }

    /// Form the intersection of two sieve expressions.
    #[must_use]
    pub fn intersection(self, other: Self) -> Self {
        Self::Inter(Box::new(self), Box::new(other))
    }

    /// Complement this sieve in the integer universe.
    #[must_use]
    pub fn complement(self) -> Self {
        Self::Compl(Box::new(self))
    }

    /// Compute the expression period as the least common multiple of its
    /// residue moduli.
    ///
    /// # Errors
    ///
    /// Returns [`SieveError::PeriodOverflow`] if the period exceeds `u64`.
    pub fn try_period(&self) -> Result<u64, SieveError> {
        match self {
            Self::Class(residue) => Ok(u64::from(residue.modulus())),
            Self::Union(left, right) | Self::Inter(left, right) => {
                checked_lcm(left.try_period()?, right.try_period()?)
            }
            Self::Compl(inner) => inner.try_period(),
            Self::Empty | Self::Full => Ok(1),
        }
    }

    /// Compute the expression period.
    ///
    /// # Panics
    ///
    /// Panics if the least common multiple exceeds `u64`. Use
    /// [`Self::try_period`] for untrusted expressions.
    #[must_use]
    pub fn period(&self) -> u64 {
        self.try_period()
            .expect("sieve period must be representable as u64")
    }

    /// Test integer membership directly from the expression.
    ///
    /// Signed inputs use Euclidean remainder, so residue classes extend
    /// correctly through negative integers.
    #[must_use]
    pub fn contains(&self, n: i64) -> bool {
        match self {
            Self::Class(residue) => residue.contains(n),
            Self::Union(left, right) => left.contains(n) || right.contains(n),
            Self::Inter(left, right) => left.contains(n) && right.contains(n),
            Self::Compl(inner) => !inner.contains(n),
            Self::Empty => false,
            Self::Full => true,
        }
    }

    /// Materialize and minimize the canonical finite bitset denotation.
    ///
    /// # Errors
    ///
    /// Returns [`SieveError::PeriodOverflow`] if the expression period
    /// exceeds `u64`, or [`SieveError::PeriodTooLarge`] if materializing it
    /// would exceed [`MAX_NORMAL_PERIOD`].
    pub fn try_normal_form(&self) -> Result<SieveNormal, SieveError> {
        let period = self.try_period()?;
        ensure_materializable(period)?;
        Ok(SieveNormal::from_predicate(period, |index| {
            self.contains(index as i64)
        }))
    }

    /// Materialize and minimize the canonical finite bitset denotation.
    ///
    /// # Panics
    ///
    /// Panics if the expression's period cannot be safely materialized. Use
    /// [`Self::try_normal_form`] for untrusted expressions.
    #[must_use]
    pub fn normal_form(&self) -> SieveNormal {
        self.try_normal_form()
            .expect("sieve normal form must fit the materialization limit")
    }

    /// Interpret one period as grid-aligned tick positions in a half-open
    /// range.
    ///
    /// A non-positive `unit` has no valid grid and returns an empty vector.
    #[must_use]
    pub fn onsets_in(&self, range: TickRange, unit: Ticks) -> Vec<Ticks> {
        if unit <= 0 || range.start >= range.end {
            return Vec::new();
        }
        let first_index = ceil_div(range.start, unit);
        let end_index = ceil_div(range.end, unit);
        (first_index..end_index)
            .filter(|index| self.contains(*index))
            .filter_map(|index| index.checked_mul(unit))
            .collect()
    }

    /// Interpret the sieve over the complete certified cyclic carrier `Zn<N>`.
    #[must_use]
    pub fn pitch_classes<const N: u32>(&self) -> Vec<Zn<N>> {
        (0..N)
            .filter(|value| self.contains(i64::from(*value)))
            .map(Zn::new)
            .collect()
    }

    /// Interpret one expression period as orbit points `x0.act(g^n)`.
    ///
    /// The result is ordered by the canonical nonnegative exponent
    /// representatives. Repeated orbit points are retained because the action
    /// need not be free.
    ///
    /// # Errors
    ///
    /// Returns the same bounded-period errors as [`Self::try_normal_form`].
    pub fn try_interpret<G, X>(&self, x0: &X, generator: &G) -> Result<Vec<X>, SieveError>
    where
        G: Group,
        X: GroupAction<G>,
    {
        let period = self.try_period()?;
        ensure_materializable(period)?;
        let mut point = x0.clone();
        let mut output = Vec::new();
        for exponent in 0..period {
            if self.contains(exponent as i64) {
                output.push(point.clone());
            }
            point = point.act(generator);
        }
        Ok(output)
    }

    /// Interpret one expression period as orbit points `x0.act(g^n)`.
    ///
    /// # Panics
    ///
    /// Panics if the expression's period cannot be safely enumerated. Use
    /// [`Self::try_interpret`] for untrusted expressions.
    #[must_use]
    pub fn interpret<G, X>(&self, x0: &X, generator: &G) -> Vec<X>
    where
        G: Group,
        X: GroupAction<G>,
    {
        self.try_interpret(x0, generator)
            .expect("sieve orbit must fit the materialization limit")
    }
}

impl BitOr for Sieve {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        self.union(rhs)
    }
}

impl BitAnd for Sieve {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        self.intersection(rhs)
    }
}

impl Not for Sieve {
    type Output = Self;

    fn not(self) -> Self::Output {
        self.complement()
    }
}

/// Canonical bitset for a sieve's least semantic period.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SieveNormal {
    period: u64,
    mask: Vec<u64>,
}

impl SieveNormal {
    /// Canonical empty sieve.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            period: 1,
            mask: vec![0],
        }
    }

    /// Canonical full sieve.
    #[must_use]
    pub fn full() -> Self {
        Self {
            period: 1,
            mask: vec![1],
        }
    }

    /// Enumerate the complete 64-element Boolean algebra of subsets of
    /// `Z/6Z`, reduced to canonical normal forms.
    ///
    /// This is the finite carrier used for exhaustive
    /// [`panproto_gat::check_model`] certification. It deliberately uses
    /// period six rather than period twelve: three-variable distributivity
    /// equations over all `2^12` subsets would require roughly
    /// `6.9 * 10^10` assignments.
    #[must_use]
    pub fn period_six_carrier() -> Vec<Self> {
        (0_u64..64)
            .map(|bits| Self::from_predicate(6, |index| bits & (1_u64 << index) != 0))
            .collect()
    }

    /// The least positive semantic period.
    #[must_use]
    pub const fn period(&self) -> u64 {
        self.period
    }

    /// Borrow the canonical packed bitset.
    ///
    /// Bits beyond [`Self::period`] in the final word are always zero.
    #[must_use]
    pub fn mask(&self) -> &[u64] {
        &self.mask
    }

    /// Test membership by reducing the integer into the canonical period.
    #[must_use]
    pub fn contains(&self, n: i64) -> bool {
        let index = n.rem_euclid(self.period as i64) as u64;
        self.bit(index)
    }

    /// Canonically combine two normal forms by union.
    ///
    /// # Errors
    ///
    /// Returns an error if their shared period cannot be safely materialized.
    pub fn union(&self, other: &Self) -> Result<Self, SieveError> {
        self.combine(other, |left, right| left || right)
    }

    /// Canonically combine two normal forms by intersection.
    ///
    /// # Errors
    ///
    /// Returns an error if their shared period cannot be safely materialized.
    pub fn intersection(&self, other: &Self) -> Result<Self, SieveError> {
        self.combine(other, |left, right| left && right)
    }

    /// Canonically complement this normal form.
    #[must_use]
    pub fn complement(&self) -> Self {
        Self::from_predicate(self.period, |index| !self.bit(index))
    }

    fn from_predicate(period: u64, pred: impl Fn(u64) -> bool) -> Self {
        let mut mask = vec![0_u64; words_for(period)];
        for index in 0..period {
            if pred(index) {
                set_bit(&mut mask, index);
            }
        }
        minimize(period, &mask)
    }

    fn bit(&self, index: u64) -> bool {
        bit(&self.mask, index % self.period)
    }

    fn combine(
        &self,
        other: &Self,
        operation: impl Fn(bool, bool) -> bool,
    ) -> Result<Self, SieveError> {
        let period = checked_lcm(self.period, other.period)?;
        ensure_materializable(period)?;
        Ok(Self::from_predicate(period, |index| {
            operation(self.bit(index), other.bit(index))
        }))
    }

    pub(crate) fn to_model_value(&self) -> ModelValue {
        ModelValue::List(vec![
            ModelValue::Int(self.period as i64),
            ModelValue::List(
                self.mask
                    .iter()
                    .map(|word| ModelValue::Int(*word as i64))
                    .collect(),
            ),
        ])
    }

    pub(crate) fn from_model_value(value: &ModelValue) -> Result<Self, String> {
        let ModelValue::List(parts) = value else {
            return Err(format!("SieveNormal expects [period, mask], got {value:?}"));
        };
        let [ModelValue::Int(period), ModelValue::List(words)] = parts.as_slice() else {
            return Err(format!(
                "SieveNormal expects [Int, List<Int>], got {value:?}"
            ));
        };
        let period = u64::try_from(*period)
            .ok()
            .filter(|period| *period > 0)
            .ok_or_else(|| "SieveNormal period must be positive".to_owned())?;
        ensure_materializable(period).map_err(|error| error.to_string())?;
        if words.len() != words_for(period) {
            return Err(format!(
                "SieveNormal period {period} needs {} mask words, got {}",
                words_for(period),
                words.len()
            ));
        }
        let mask = words
            .iter()
            .map(|word| match word {
                ModelValue::Int(word) => Ok(*word as u64),
                other => Err(format!("SieveNormal mask expects Int, got {other:?}")),
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(minimize(period, &mask))
    }
}

fn minimize(period: u64, mask: &[u64]) -> SieveNormal {
    for divisor in divisors(period) {
        if (0..period).all(|index| bit(mask, index) == bit(mask, index % divisor)) {
            let mut reduced = vec![0_u64; words_for(divisor)];
            for index in 0..divisor {
                if bit(mask, index) {
                    set_bit(&mut reduced, index);
                }
            }
            clear_unused_bits(&mut reduced, divisor);
            return SieveNormal {
                period: divisor,
                mask: reduced,
            };
        }
    }
    unreachable!("the original period always repeats itself")
}

#[allow(clippy::manual_is_multiple_of)] // `is_multiple_of` is newer than the workspace MSRV.
fn divisors(n: u64) -> Vec<u64> {
    let mut low = Vec::new();
    let mut high = Vec::new();
    let mut divisor = 1_u64;
    while divisor <= n / divisor {
        if n % divisor == 0 {
            low.push(divisor);
            if divisor != n / divisor {
                high.push(n / divisor);
            }
        }
        divisor += 1;
    }
    high.reverse();
    low.extend(high);
    low
}

fn checked_lcm(left: u64, right: u64) -> Result<u64, SieveError> {
    let divisor = gcd(left, right);
    (left / divisor)
        .checked_mul(right)
        .ok_or(SieveError::PeriodOverflow)
}

const fn gcd(mut left: u64, mut right: u64) -> u64 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left
}

fn ensure_materializable(period: u64) -> Result<(), SieveError> {
    if period <= MAX_NORMAL_PERIOD {
        Ok(())
    } else {
        Err(SieveError::PeriodTooLarge {
            period,
            limit: MAX_NORMAL_PERIOD,
        })
    }
}

fn words_for(period: u64) -> usize {
    period.div_ceil(64) as usize
}

fn bit(mask: &[u64], index: u64) -> bool {
    mask[index as usize / 64] & (1_u64 << (index % 64)) != 0
}

fn set_bit(mask: &mut [u64], index: u64) {
    mask[index as usize / 64] |= 1_u64 << (index % 64);
}

fn clear_unused_bits(mask: &mut [u64], period: u64) {
    let used = period % 64;
    if used != 0 {
        let keep = (1_u64 << used) - 1;
        if let Some(last) = mask.last_mut() {
            *last &= keep;
        }
    }
}

const fn ceil_div(value: i64, positive_divisor: i64) -> i64 {
    let quotient = value.div_euclid(positive_divisor);
    if value.rem_euclid(positive_divisor) == 0 {
        quotient
    } else {
        quotient + 1
    }
}

#[cfg(test)]
mod tests {
    use neume_core::SIXTEENTH;
    use proptest::prelude::*;

    use super::*;
    use crate::instances::n_edo::PitchClassN;
    use crate::instances::zn::Zn;

    fn class(modulus: u32, shift: u32) -> Sieve {
        Sieve::class(modulus, shift).expect("test residue is valid")
    }

    #[test]
    fn residues_use_euclidean_remainder() {
        let sieve = class(3, 1);
        assert!(sieve.contains(-2));
        assert!(sieve.contains(1));
        assert!(!sieve.contains(-1));
        assert!(matches!(Sieve::class(0, 0), Err(SieveError::ZeroModulus)));
    }

    #[test]
    fn normal_form_is_semantic_and_minimal() {
        assert_eq!((!class(2, 0)).normal_form(), class(2, 1).normal_form());
        assert_eq!(
            (class(4, 0) | class(4, 2)).normal_form(),
            class(2, 0).normal_form()
        );
        assert_ne!(class(3, 0).normal_form(), class(3, 1).normal_form());
        assert_eq!(Sieve::Full.normal_form().period(), 1);
        assert_eq!(Sieve::Empty.normal_form().period(), 1);
    }

    #[test]
    fn normal_form_operations_are_boolean_homomorphisms() {
        let left = class(3, 0);
        let right = class(4, 1);
        let left_nf = left.normal_form();
        let right_nf = right.normal_form();
        assert_eq!(
            (left.clone() | right.clone()).normal_form(),
            left_nf.union(&right_nf).unwrap()
        );
        assert_eq!(
            (left.clone() & right.clone()).normal_form(),
            left_nf.intersection(&right_nf).unwrap()
        );
        assert_eq!((!left).normal_form(), left_nf.complement());
    }

    #[test]
    fn interpretations_land_in_ticks_cyclic_carriers_and_actions() {
        let threes = class(3, 0);
        assert_eq!(
            threes.onsets_in(TickRange::new(0, SIXTEENTH * 9), SIXTEENTH),
            vec![0, SIXTEENTH * 3, SIXTEENTH * 6]
        );
        assert_eq!(
            threes.onsets_in(TickRange::new(-SIXTEENTH * 4, SIXTEENTH), SIXTEENTH),
            vec![-SIXTEENTH * 3, 0]
        );
        assert!(
            Sieve::Empty
                .onsets_in(TickRange::new(0, SIXTEENTH * 4), SIXTEENTH)
                .is_empty()
        );

        assert_eq!(
            class(3, 1)
                .pitch_classes::<12>()
                .into_iter()
                .map(Zn::value)
                .collect::<Vec<_>>(),
            vec![1, 4, 7, 10]
        );

        let orbit = class(3, 0).interpret(&PitchClassN::<12>::new(2), &Zn::<12>::new(1));
        assert_eq!(
            orbit
                .into_iter()
                .map(PitchClassN::value)
                .collect::<Vec<_>>(),
            vec![2]
        );
    }

    proptest! {
        #[test]
        fn boolean_normal_forms_are_homomorphic(
            left_modulus in 1_u32..=12,
            left_shift in 0_u32..24,
            right_modulus in 1_u32..=12,
            right_shift in 0_u32..24,
        ) {
            let left = class(left_modulus, left_shift);
            let right = class(right_modulus, right_shift);
            let shared = checked_lcm(left.period(), right.period()).unwrap();
            let union = (left.clone() | right.clone()).normal_form();
            let inter = (left.clone() & right.clone()).normal_form();

            prop_assert_eq!(
                union,
                left.normal_form().union(&right.normal_form()).unwrap()
            );
            prop_assert_eq!(
                inter,
                left.normal_form().intersection(&right.normal_form()).unwrap()
            );
            prop_assert_eq!(
                (!left.clone()).normal_form(),
                left.normal_form().complement()
            );
            prop_assert_eq!(shared % (left | right).normal_form().period(), 0);
        }
    }
}
