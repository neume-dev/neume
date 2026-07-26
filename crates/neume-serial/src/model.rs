//! Structural carriers and affine operations.

use neume_cat::instances::onset_set::OnsetSet;
use neume_cat::instances::series::{SerialOp, Series, SeriesError};
use neume_cat::instances::zn::Zn;
use neume_cat::{GroupAction, traits::Group};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use std::collections::BTreeSet;
use std::fmt;

/// Interval-class counts for classes 1 through 6.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct IntervalClassVector([u16; 6]);

impl IntervalClassVector {
    /// Construct an interval-class vector from canonical class-1 through
    /// class-6 counts.
    #[must_use]
    pub const fn new(counts: [u16; 6]) -> Self {
        Self(counts)
    }

    /// Return counts for interval classes 1 through 6.
    #[must_use]
    pub const fn counts(self) -> [u16; 6] {
        self.0
    }

    /// Return one interval-class count.
    ///
    /// # Errors
    ///
    /// Returns [`SerialError::InvalidIntervalClass`] unless `class` is in
    /// `1..=6`.
    pub fn count(self, class: u8) -> Result<u16, SerialError> {
        let index = class
            .checked_sub(1)
            .filter(|index| *index < 6)
            .ok_or(SerialError::InvalidIntervalClass(class))?;
        Ok(self.0[usize::from(index)])
    }
}

/// An unordered subset of the twelve pitch classes.
///
/// Duplicate constructor inputs collapse by set semantics. No root, bass,
/// chord quality, spelling, or register is stored.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct PitchClassSet {
    carrier: OnsetSet<12>,
}

impl PitchClassSet {
    /// Construct a pitch-class set, rejecting values outside `0..12`.
    pub fn try_new(values: impl IntoIterator<Item = u8>) -> Result<Self, SerialError> {
        let mut bits = 0_u64;
        for value in values {
            validate_pitch_class(value)?;
            bits |= 1_u64 << value;
        }
        Ok(Self {
            carrier: OnsetSet::new(bits),
        })
    }

    /// Construct from a canonical twelve-bit membership mask.
    pub fn from_bits(bits: u16) -> Result<Self, SerialError> {
        if bits & !0x0fff != 0 {
            return Err(SerialError::InvalidSetBits(bits));
        }
        Ok(Self {
            carrier: OnsetSet::new(u64::from(bits)),
        })
    }

    /// The empty pitch-class set.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            carrier: OnsetSet::empty(),
        }
    }

    /// Return the canonical twelve-bit membership mask.
    #[must_use]
    pub const fn bits(self) -> u16 {
        self.carrier.bits() as u16
    }

    /// Return the number of distinct pitch classes.
    #[must_use]
    pub const fn len(self) -> usize {
        self.bits().count_ones() as usize
    }

    /// Return whether the set is empty.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.bits() == 0
    }

    /// Test membership, rejecting an out-of-range query rather than reducing
    /// it silently.
    pub fn contains(self, pitch_class: u8) -> Result<bool, SerialError> {
        validate_pitch_class(pitch_class)?;
        Ok(self.carrier.contains(u32::from(pitch_class)))
    }

    /// Return members in ascending canonical order.
    #[must_use]
    pub fn pitch_classes(self) -> Vec<u8> {
        (0_u8..12)
            .filter(|pitch_class| self.carrier.contains(u32::from(*pitch_class)))
            .collect()
    }

    /// Set union.
    #[must_use]
    pub fn union(self, other: Self) -> Self {
        Self {
            carrier: self.carrier.union(other.carrier),
        }
    }

    /// Set intersection.
    #[must_use]
    pub fn intersection(self, other: Self) -> Self {
        Self {
            carrier: self.carrier.intersect(other.carrier),
        }
    }

    /// Complement in the complete twelve-pitch-class universe.
    #[must_use]
    pub fn complement(self) -> Self {
        Self {
            carrier: self.carrier.complement(),
        }
    }

    /// Transpose the set through the existing cyclic-set action.
    #[must_use]
    pub fn transpose(self, amount: u8) -> Self {
        Self {
            carrier: self.carrier.act(&Zn::new(u32::from(amount))),
        }
    }

    /// Invert every member about the stated pitch-class sum.
    #[must_use]
    pub fn invert(self, axis: u8) -> Self {
        self.apply_serial(SerialOp::inversion(u32::from(axis)))
    }

    /// Multiply every member by a unit modulo twelve.
    ///
    /// # Errors
    ///
    /// Returns [`SerialError::NonUnitMultiplier`] for a multiplier that would
    /// collapse distinct pitch classes.
    pub fn multiply(self, multiplier: u8) -> Result<Self, SerialError> {
        let operation = SerialOp::multiplication(u32::from(multiplier))
            .map_err(|_| SerialError::NonUnitMultiplier(multiplier % 12))?;
        Ok(self.apply_serial(operation))
    }

    /// Return the packed-left normal order, retaining its original
    /// pitch-class representatives.
    #[must_use]
    pub fn normal_order(self) -> Vec<u8> {
        packed_left_normal_order(&self.pitch_classes())
    }

    /// Return the normal form transposed to begin at zero.
    #[must_use]
    pub fn normal_form(self) -> Vec<u8> {
        normalize_order(&self.normal_order())
    }

    /// Return the transposition/inversion canonical prime form.
    #[must_use]
    pub fn prime_form(self) -> Vec<u8> {
        let normal = self.normal_form();
        let inverted = self.invert(0).normal_form();
        normal.min(inverted)
    }

    /// Count unordered interval classes 1 through 6.
    #[must_use]
    pub fn interval_class_vector(self) -> IntervalClassVector {
        let pitches = self.pitch_classes();
        let mut counts = [0_u16; 6];
        for (index, left) in pitches.iter().enumerate() {
            for right in &pitches[index + 1..] {
                let distance = (12 + i16::from(*right) - i16::from(*left)) % 12;
                let class = distance.min(12 - distance);
                if class > 0 {
                    counts[usize::try_from(class - 1).expect("class is in 1..=6")] += 1;
                }
            }
        }
        IntervalClassVector::new(counts)
    }

    fn apply_serial(self, operation: SerialOp<12>) -> Self {
        let series = Series::from_values(self.pitch_classes().into_iter().map(u32::from));
        let transformed = series.act(&operation);
        Self::try_new(
            transformed
                .pitches()
                .iter()
                .map(|pitch| u8::try_from(pitch.value()).expect("12-EDO fits u8")),
        )
        .expect("a checked affine operation stays in the pitch-class carrier")
    }
}

impl fmt::Debug for PitchClassSet {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("PitchClassSet")
            .field(&self.pitch_classes())
            .finish()
    }
}

impl Serialize for PitchClassSet {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        self.pitch_classes().serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for PitchClassSet {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let values = Vec::<u8>::deserialize(deserializer)?;
        Self::try_new(values).map_err(de::Error::custom)
    }
}

/// A pitch-class series whose tuple order is semantically significant.
///
/// Repeated pitch classes are accepted because ordered segments, derived
/// arrays, and complete rows are all useful objects. Use
/// [`Self::is_twelve_tone_row`] when a permutation of the aggregate is
/// required.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct OrderedSeries {
    carrier: Series<12>,
}

impl OrderedSeries {
    /// Construct an ordered series, rejecting values outside `0..12`.
    pub fn try_new(values: impl IntoIterator<Item = u8>) -> Result<Self, SerialError> {
        let values = values.into_iter().collect::<Vec<_>>();
        for value in &values {
            validate_pitch_class(*value)?;
        }
        Ok(Self {
            carrier: Series::from_values(values.into_iter().map(u32::from)),
        })
    }

    /// Borrow the ordered pitch-class values.
    #[must_use]
    pub fn pitch_classes(&self) -> Vec<u8> {
        self.carrier
            .pitches()
            .iter()
            .map(|pitch| u8::try_from(pitch.value()).expect("12-EDO fits u8"))
            .collect()
    }

    /// Number of ordered positions.
    #[must_use]
    pub fn len(&self) -> usize {
        self.carrier.pitches().len()
    }

    /// Return whether the series is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.carrier.pitches().is_empty()
    }

    /// Return whether no pitch class occurs more than once.
    #[must_use]
    pub fn has_distinct_pitch_classes(&self) -> bool {
        let pitches = self.pitch_classes();
        pitches.iter().copied().collect::<BTreeSet<_>>().len() == pitches.len()
    }

    /// Return whether this is a permutation of all twelve pitch classes.
    #[must_use]
    pub fn is_twelve_tone_row(&self) -> bool {
        self.len() == 12 && self.has_distinct_pitch_classes()
    }

    /// Forget tuple order and retain pitch-class membership.
    #[must_use]
    pub fn aggregate(&self) -> PitchClassSet {
        PitchClassSet::try_new(self.pitch_classes())
            .expect("an ordered series contains checked pitch classes")
    }

    /// Transpose every position.
    #[must_use]
    pub fn transpose(&self, amount: u8) -> Self {
        Self {
            carrier: self.carrier.t(u32::from(amount)),
        }
    }

    /// Invert every position about the stated pitch-class sum.
    #[must_use]
    pub fn invert(&self, axis: u8) -> Self {
        Self {
            carrier: self.carrier.i(u32::from(axis)),
        }
    }

    /// Reverse tuple order without changing pitch classes.
    #[must_use]
    pub fn retrograde(&self) -> Self {
        Self {
            carrier: self.carrier.r(),
        }
    }

    /// Multiply every position by a unit modulo twelve.
    ///
    /// # Errors
    ///
    /// Returns [`SerialError::NonUnitMultiplier`] for a multiplier that is not
    /// invertible modulo twelve.
    pub fn multiply(&self, multiplier: u8) -> Result<Self, SerialError> {
        self.carrier
            .m(u32::from(multiplier))
            .map(|carrier| Self { carrier })
            .map_err(|_| SerialError::NonUnitMultiplier(multiplier % 12))
    }

    /// Apply a complete checked affine/order operation.
    #[must_use]
    pub fn apply(&self, operation: SerialOperation) -> Self {
        Self {
            carrier: self.carrier.act(&operation.into_cat()),
        }
    }
}

impl fmt::Debug for OrderedSeries {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("OrderedSeries")
            .field(&self.pitch_classes())
            .finish()
    }
}

impl Serialize for OrderedSeries {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        self.pitch_classes().serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for OrderedSeries {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let values = Vec::<u8>::deserialize(deserializer)?;
        Self::try_new(values).map_err(de::Error::custom)
    }
}

/// Public, serializable description of one checked affine/order group
/// element.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SerialOperation {
    translation: u8,
    inverted: bool,
    retrograde: bool,
    multiplier: u8,
}

impl SerialOperation {
    /// Construct an operation whose multiplier must be a unit modulo twelve.
    pub fn new(
        translation: u8,
        inverted: bool,
        retrograde: bool,
        multiplier: u8,
    ) -> Result<Self, SerialError> {
        let operation = SerialOp::<12>::new(
            u32::from(translation),
            inverted,
            retrograde,
            u32::from(multiplier),
        )
        .map_err(|_| SerialError::NonUnitMultiplier(multiplier % 12))?;
        Ok(Self::from_cat(operation))
    }

    /// A pure transposition.
    #[must_use]
    pub fn transposition(amount: u8) -> Self {
        Self::from_cat(SerialOp::translation(u32::from(amount)))
    }

    /// A pure inversion about a pitch-class sum.
    #[must_use]
    pub fn inversion(axis: u8) -> Self {
        Self::from_cat(SerialOp::inversion(u32::from(axis)))
    }

    /// Pure retrograde.
    #[must_use]
    pub fn retrograde() -> Self {
        Self::from_cat(SerialOp::retrograde())
    }

    /// Pure multiplication by a unit modulo twelve.
    pub fn multiplication(multiplier: u8) -> Result<Self, SerialError> {
        SerialOp::multiplication(u32::from(multiplier))
            .map(Self::from_cat)
            .map_err(|_| SerialError::NonUnitMultiplier(multiplier % 12))
    }

    /// Canonical translation component.
    #[must_use]
    pub const fn translation(self) -> u8 {
        self.translation
    }

    /// Whether pitch classes are inverted.
    #[must_use]
    pub const fn is_inverted(self) -> bool {
        self.inverted
    }

    /// Whether tuple order is reversed.
    #[must_use]
    pub const fn is_retrograde(self) -> bool {
        self.retrograde
    }

    /// Canonical unit multiplier.
    #[must_use]
    pub const fn multiplier(self) -> u8 {
        self.multiplier
    }

    /// Group inverse.
    #[must_use]
    pub fn inverse(self) -> Self {
        Self::from_cat(self.into_cat().inverse())
    }

    /// Enumerate the complete affine/order operation group.
    #[must_use]
    pub fn carrier() -> Vec<Self> {
        SerialOp::<12>::carrier()
            .into_iter()
            .map(Self::from_cat)
            .collect()
    }

    pub(crate) fn into_cat(self) -> SerialOp<12> {
        SerialOp::new(
            u32::from(self.translation),
            self.inverted,
            self.retrograde,
            u32::from(self.multiplier),
        )
        .expect("SerialOperation stores only checked units")
    }

    fn from_cat(operation: SerialOp<12>) -> Self {
        Self {
            translation: u8::try_from(operation.translation_component().value())
                .expect("12-EDO fits u8"),
            inverted: operation.is_inverted(),
            retrograde: operation.is_retrograde(),
            multiplier: u8::try_from(operation.multiplier()).expect("12-EDO fits u8"),
        }
    }
}

/// Invalid structural serial/set input or operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SerialError {
    /// A pitch-class value was not in `0..12`.
    #[error("pitch class {0} is outside 0..12")]
    InvalidPitchClass(u8),
    /// A set bit mask used bits outside the twelve-pitch-class carrier.
    #[error("pitch-class set mask 0x{0:04x} uses bits outside the low twelve")]
    InvalidSetBits(u16),
    /// Multiplication is invertible only for units modulo twelve.
    #[error("multiplier {0} is not a unit modulo twelve")]
    NonUnitMultiplier(u8),
    /// Interval classes are numbered 1 through 6.
    #[error("interval class {0} is outside 1..=6")]
    InvalidIntervalClass(u8),
    /// Combinatorial segments must contribute exactly one twelve-class
    /// aggregate.
    #[error("two combinatorial segments of length {0} do not total twelve positions")]
    InvalidCombinatorialSegmentLength(usize),
    /// A requested segment extends beyond one of the series.
    #[error("segment length {segment_len} exceeds series length {series_len}")]
    SegmentOutOfBounds {
        /// Requested opening-segment length.
        segment_len: usize,
        /// Available series length.
        series_len: usize,
    },
    /// The two selected segments do not form the complete aggregate.
    #[error("selected segments are not combinatorial")]
    NotCombinatorial,
}

impl From<SeriesError> for SerialError {
    fn from(error: SeriesError) -> Self {
        match error {
            SeriesError::NonUnit { value, .. } => {
                Self::NonUnitMultiplier(u8::try_from(value).unwrap_or(u8::MAX))
            }
            SeriesError::ZeroModulus => unreachable!("this package fixes a positive modulus"),
        }
    }
}

fn validate_pitch_class(value: u8) -> Result<(), SerialError> {
    (value < 12)
        .then_some(())
        .ok_or(SerialError::InvalidPitchClass(value))
}

fn packed_left_normal_order(pitches: &[u8]) -> Vec<u8> {
    if pitches.len() < 2 {
        return pitches.to_vec();
    }
    let mut rotations = (0..pitches.len())
        .map(|start| {
            (0..pitches.len())
                .map(|offset| {
                    let index = (start + offset) % pitches.len();
                    let wrap = u8::from(index < start);
                    u16::from(pitches[index]) + 12 * u16::from(wrap)
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    rotations.sort_by_key(|order| normal_order_key(order));
    rotations[0]
        .iter()
        .map(|pitch| u8::try_from(pitch % 12).expect("pitch class fits u8"))
        .collect()
}

fn normal_order_key(order: &[u16]) -> Vec<u16> {
    let first = order[0];
    let mut key = Vec::with_capacity(order.len());
    for pitch in order[1..].iter().rev() {
        key.push(*pitch - first);
    }
    key.push(first % 12);
    key
}

fn normalize_order(order: &[u8]) -> Vec<u8> {
    let Some(first) = order.first() else {
        return Vec::new();
    };
    order
        .iter()
        .map(|pitch| (12 + *pitch - *first) % 12)
        .collect()
}

impl From<SerialOp<12>> for SerialOperation {
    fn from(value: SerialOp<12>) -> Self {
        Self::from_cat(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structural_sorts_preserve_and_forget_order_explicitly() {
        let series = OrderedSeries::try_new([0, 4, 7, 4]).unwrap();
        assert_eq!(series.pitch_classes(), vec![0, 4, 7, 4]);
        assert_eq!(series.aggregate().pitch_classes(), vec![0, 4, 7]);
        assert!(!series.has_distinct_pitch_classes());
        assert_eq!(
            PitchClassSet::try_new([7, 0, 4, 7])
                .unwrap()
                .pitch_classes(),
            vec![0, 4, 7]
        );
    }

    #[test]
    fn set_forms_and_interval_vector_are_canonical() {
        let set = PitchClassSet::try_new([1, 2, 5, 6, 9, 10]).unwrap();
        assert_eq!(set.normal_order(), vec![1, 2, 5, 6, 9, 10]);
        assert_eq!(set.normal_form(), vec![0, 1, 4, 5, 8, 9]);
        assert_eq!(set.prime_form(), vec![0, 1, 4, 5, 8, 9]);
        assert_eq!(set.interval_class_vector().counts(), [3, 0, 3, 6, 3, 0]);
    }

    #[test]
    fn existing_affine_action_drives_series_and_set_operations() {
        let row = OrderedSeries::try_new([0, 1, 4, 2, 7, 6, 9, 8, 3, 5, 11, 10]).unwrap();
        assert_eq!(
            row.invert(5).retrograde().pitch_classes(),
            row.apply(
                SerialOperation::inversion(5)
                    .into_cat()
                    .op(&SerialOp::retrograde())
                    .into()
            )
            .pitch_classes()
        );
        let set = PitchClassSet::try_new([0, 1, 4]).unwrap();
        assert_eq!(set.transpose(11).pitch_classes(), vec![0, 3, 11]);
        assert_eq!(set.invert(0).pitch_classes(), vec![0, 8, 11]);
    }

    #[test]
    fn nonunit_multiplication_and_malformed_values_are_rejected() {
        assert_eq!(
            OrderedSeries::try_new([0, 12]),
            Err(SerialError::InvalidPitchClass(12))
        );
        assert_eq!(
            PitchClassSet::from_bits(0x1000),
            Err(SerialError::InvalidSetBits(0x1000))
        );
        assert_eq!(
            PitchClassSet::try_new([0, 1]).unwrap().multiply(6),
            Err(SerialError::NonUnitMultiplier(6))
        );
    }

    #[test]
    fn prime_form_and_interval_vector_are_invariant_over_every_set() {
        for bits in 0_u16..4096 {
            let set = PitchClassSet::from_bits(bits).unwrap();
            let prime = set.prime_form();
            let vector = set.interval_class_vector();
            for parameter in 0_u8..12 {
                assert_eq!(
                    set.transpose(parameter).prime_form(),
                    prime,
                    "T{parameter} changed prime form for mask {bits:#05x}"
                );
                assert_eq!(
                    set.invert(parameter).prime_form(),
                    prime,
                    "T{parameter}I changed prime form for mask {bits:#05x}"
                );
                assert_eq!(set.transpose(parameter).interval_class_vector(), vector);
                assert_eq!(set.invert(parameter).interval_class_vector(), vector);
            }
        }
    }

    #[test]
    fn complete_serial_operation_carrier_has_total_inverses() {
        let row = OrderedSeries::try_new([0, 1, 4, 2, 7, 6, 9, 8, 3, 5, 11, 10]).unwrap();
        let operations = SerialOperation::carrier();
        assert_eq!(operations.len(), 192);
        for operation in operations {
            assert_eq!(
                row.apply(operation).apply(operation.inverse()),
                row,
                "operation {operation:?} did not invert"
            );
        }
        for multiplier in 0_u8..12 {
            assert_eq!(
                SerialOperation::multiplication(multiplier).is_ok(),
                [1, 5, 7, 11].contains(&multiplier),
                "unit classification disagrees for {multiplier}"
            );
        }
    }
}
