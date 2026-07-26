//! Ordered pitch-class series and their affine serial-operation group.
//!
//! A [`SerialOp`] combines four independent musical operations:
//! translation, inversion, retrograde, and multiplication by a unit of
//! `Z/NZ`. Its pitch action is the affine map
//! `x |-> (-1)^inverted * mult * x + translation`; retrograde acts on tuple
//! order. The group operation is function composition in right-action order.

use core::fmt;

use panproto_gat::ModelValue;

use crate::instances::n_edo::PitchClassN;
use crate::instances::zn::Zn;
use crate::laws::ValueRoundTrip;
use crate::traits::{Gis, Group, GroupAction};

/// A non-empty or empty ordered tuple of pitch classes in `N`-EDO.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Series<const N: u32>(pub Vec<PitchClassN<N>>);

impl<const N: u32> Series<N> {
    /// Construct a series from pitch-class representatives, reducing mod `N`.
    #[must_use]
    pub fn from_values(values: impl IntoIterator<Item = u32>) -> Self {
        Self(values.into_iter().map(PitchClassN::new).collect())
    }

    /// Translate every member by `k`.
    #[must_use]
    pub fn t(&self, k: u32) -> Self {
        self.act(&SerialOp::translation(k))
    }

    /// Invert every member about `axis`.
    #[must_use]
    pub fn i(&self, axis: u32) -> Self {
        self.act(&SerialOp::inversion(axis))
    }

    /// Reverse tuple order without changing pitch classes.
    #[must_use]
    pub fn r(&self) -> Self {
        self.act(&SerialOp::retrograde())
    }

    /// Multiply every member by a unit of `Z/NZ`.
    ///
    /// # Errors
    ///
    /// Returns [`SeriesError::NonUnit`] when `unit` is not coprime to `N`.
    pub fn m(&self, unit: u32) -> Result<Self, SeriesError> {
        Ok(self.act(&SerialOp::multiplication(unit)?))
    }

    /// Borrow the pitch classes in tuple order.
    #[must_use]
    pub fn pitches(&self) -> &[PitchClassN<N>] {
        &self.0
    }
}

/// Failure to construct a serial group element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeriesError {
    /// A modulus of zero does not define a finite pitch-class ring.
    ZeroModulus,
    /// Multiplication is invertible only for units of `Z/NZ`.
    NonUnit {
        /// Rejected multiplier, reduced modulo `N`.
        value: u32,
        /// Active modulus.
        modulus: u32,
    },
}

impl fmt::Display for SeriesError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroModulus => formatter.write_str("a serial modulus must be positive"),
            Self::NonUnit { value, modulus } => {
                write!(formatter, "{value} is not a unit modulo {modulus}")
            }
        }
    }
}

impl std::error::Error for SeriesError {}

/// One element of the affine serial-operation group over `Z/NZ`.
///
/// The multiplier is always a unit. Construction is checked, so every value
/// has a total inverse and the `Group` implementation remains closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SerialOp<const N: u32> {
    translation: Zn<N>,
    inverted: bool,
    retrograde: bool,
    multiplier: u32,
}

impl<const N: u32> SerialOp<N> {
    /// Construct a checked serial operation.
    ///
    /// # Errors
    ///
    /// Returns [`SeriesError::NonUnit`] when `multiplier` is not invertible.
    pub fn new(
        translation: u32,
        inverted: bool,
        retrograde: bool,
        multiplier: u32,
    ) -> Result<Self, SeriesError> {
        if N == 0 {
            return Err(SeriesError::ZeroModulus);
        }
        let multiplier = multiplier % N;
        if gcd(multiplier, N) != 1 {
            return Err(SeriesError::NonUnit {
                value: multiplier,
                modulus: N,
            });
        }
        Ok(Self {
            translation: Zn::new(translation),
            inverted,
            retrograde,
            multiplier,
        })
    }

    /// Translate every pitch class by `amount`.
    #[must_use]
    pub fn translation(amount: u32) -> Self {
        Self::new(amount, false, false, 1).expect("one is a unit for every positive serial modulus")
    }

    /// Invert every pitch class about `axis`.
    #[must_use]
    pub fn inversion(axis: u32) -> Self {
        Self::new(axis, true, false, 1).expect("one is a unit for every positive serial modulus")
    }

    /// Reverse tuple order.
    #[must_use]
    pub fn retrograde() -> Self {
        Self::new(0, false, true, 1).expect("one is a unit for every positive serial modulus")
    }

    /// Multiply pitch classes by `unit`.
    ///
    /// # Errors
    ///
    /// Returns [`SeriesError::NonUnit`] when `unit` is not invertible.
    pub fn multiplication(unit: u32) -> Result<Self, SeriesError> {
        Self::new(0, false, false, unit)
    }

    /// Translation component in `Z/NZ`.
    #[must_use]
    pub const fn translation_component(&self) -> Zn<N> {
        self.translation
    }

    /// Whether the affine pitch map includes inversion.
    #[must_use]
    pub const fn is_inverted(&self) -> bool {
        self.inverted
    }

    /// Whether tuple order is reversed.
    #[must_use]
    pub const fn is_retrograde(&self) -> bool {
        self.retrograde
    }

    /// Unit multiplier in canonical range.
    #[must_use]
    pub const fn multiplier(&self) -> u32 {
        self.multiplier
    }

    /// Enumerate the complete finite carrier.
    #[must_use]
    pub fn carrier() -> Vec<Self> {
        assert!(N > 0, "a serial modulus must be positive");
        let units = (0..N).filter(|value| gcd(*value, N) == 1);
        let mut carrier = Vec::new();
        for multiplier in units {
            for translation in 0..N {
                for inverted in [false, true] {
                    for retrograde in [false, true] {
                        carrier.push(
                            Self::new(translation, inverted, retrograde, multiplier)
                                .expect("enumerated multipliers are units"),
                        );
                    }
                }
            }
        }
        carrier
    }

    fn coefficient(self) -> u32 {
        if self.inverted {
            mod_neg::<N>(self.multiplier)
        } else {
            self.multiplier
        }
    }
}

impl<const N: u32> Group for SerialOp<N> {
    fn identity() -> Self {
        Self::new(0, false, false, 1).expect("one is a unit for every positive serial modulus")
    }

    fn op(&self, other: &Self) -> Self {
        // Right action compatibility requires `g.op(h)` to denote first `g`,
        // then `h`: h(g(x)) = c_h*c_g*x + c_h*t_g + t_h.
        let translated = mod_add::<N>(
            mod_mul::<N>(other.coefficient(), self.translation.value()),
            other.translation.value(),
        );
        Self::new(
            translated,
            self.inverted ^ other.inverted,
            self.retrograde ^ other.retrograde,
            mod_mul::<N>(self.multiplier, other.multiplier),
        )
        .expect("products of units are units")
    }

    fn inverse(&self) -> Self {
        let inverse_multiplier =
            modular_inverse(self.multiplier, N).expect("SerialOp stores only units");
        let inverse_coefficient = if self.inverted {
            mod_neg::<N>(inverse_multiplier)
        } else {
            inverse_multiplier
        };
        let inverse_translation =
            mod_neg::<N>(mod_mul::<N>(inverse_coefficient, self.translation.value()));
        Self::new(
            inverse_translation,
            self.inverted,
            self.retrograde,
            inverse_multiplier,
        )
        .expect("the inverse of a unit is a unit")
    }

    fn to_value(&self) -> ModelValue {
        ModelValue::List(vec![
            ModelValue::Int(i64::from(self.translation.value())),
            ModelValue::Bool(self.inverted),
            ModelValue::Bool(self.retrograde),
            ModelValue::Int(i64::from(self.multiplier)),
        ])
    }

    fn from_value(value: &ModelValue) -> Result<Self, String> {
        let ModelValue::List(parts) = value else {
            return Err(format!(
                "SerialOp<{N}>::from_value: expected List, got {value:?}"
            ));
        };
        let [
            ModelValue::Int(translation),
            ModelValue::Bool(inverted),
            ModelValue::Bool(retrograde),
            ModelValue::Int(multiplier),
        ] = parts.as_slice()
        else {
            return Err(format!(
                "SerialOp<{N}>::from_value: expected [Int, Bool, Bool, Int]"
            ));
        };
        let translation = reduce_signed(*translation, N)?;
        let multiplier = reduce_signed(*multiplier, N)?;
        Self::new(translation, *inverted, *retrograde, multiplier)
            .map_err(|error| error.to_string())
    }
}

impl<const N: u32> GroupAction<SerialOp<N>> for Series<N> {
    fn act(&self, operation: &SerialOp<N>) -> Self {
        let origin = PitchClassN::<N>::new(0);
        let mut pitches = self
            .0
            .iter()
            .map(|pitch| {
                let interval = PitchClassN::<N>::interval(&origin, pitch);
                let oriented = if operation.inverted {
                    interval.inverse()
                } else {
                    interval
                };
                let multiplied = Zn::new(mod_mul::<N>(oriented.value(), operation.multiplier));
                let translated = multiplied.op(&operation.translation);
                PitchClassN::translate(&origin, &translated)
            })
            .collect::<Vec<_>>();
        if operation.retrograde {
            pitches.reverse();
        }
        Self(pitches)
    }
}

impl<const N: u32> ValueRoundTrip for Series<N> {
    fn to_modelvalue(&self) -> ModelValue {
        ModelValue::List(
            self.0
                .iter()
                .map(|pitch| ModelValue::Int(i64::from(pitch.value())))
                .collect(),
        )
    }

    fn from_modelvalue(value: &ModelValue) -> Result<Self, String> {
        let ModelValue::List(items) = value else {
            return Err(format!(
                "Series<{N}>::from_modelvalue: expected List, got {value:?}"
            ));
        };
        items
            .iter()
            .map(|item| match item {
                ModelValue::Int(value) => reduce_signed(*value, N).map(PitchClassN::new),
                other => Err(format!(
                    "Series<{N}>::from_modelvalue: expected Int, got {other:?}"
                )),
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Self)
    }
}

const fn gcd(mut left: u32, mut right: u32) -> u32 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left
}

fn modular_inverse(value: u32, modulus: u32) -> Option<u32> {
    if modulus == 0 {
        return None;
    }
    let (mut old_remainder, mut remainder) = (i128::from(value), i128::from(modulus));
    let (mut old_coefficient, mut coefficient) = (1_i128, 0_i128);
    while remainder != 0 {
        let quotient = old_remainder / remainder;
        (old_remainder, remainder) = (remainder, old_remainder - quotient * remainder);
        (old_coefficient, coefficient) = (coefficient, old_coefficient - quotient * coefficient);
    }
    (old_remainder == 1).then(|| old_coefficient.rem_euclid(i128::from(modulus)) as u32)
}

fn reduce_signed(value: i64, modulus: u32) -> Result<u32, String> {
    if modulus == 0 {
        return Err("a serial modulus must be positive".to_owned());
    }
    Ok(i128::from(value).rem_euclid(i128::from(modulus)) as u32)
}

fn mod_add<const N: u32>(left: u32, right: u32) -> u32 {
    assert!(N > 0, "a serial modulus must be positive");
    ((u128::from(left) + u128::from(right)) % u128::from(N)) as u32
}

fn mod_mul<const N: u32>(left: u32, right: u32) -> u32 {
    assert!(N > 0, "a serial modulus must be positive");
    ((u128::from(left) * u128::from(right)) % u128::from(N)) as u32
}

fn mod_neg<const N: u32>(value: u32) -> u32 {
    assert!(N > 0, "a serial modulus must be positive");
    if value.is_multiple_of(N) {
        0
    } else {
        N - value % N
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::laws::{check_group_action_model, check_group_model};

    fn values<const N: u32>(series: &Series<N>) -> Vec<u32> {
        series.pitches().iter().map(|pitch| pitch.value()).collect()
    }

    #[test]
    fn serial_op_passes_complete_finite_group_model() {
        let carrier = SerialOp::<3>::carrier();
        let violations =
            check_group_model("SerialOp<3>", &carrier).expect("finite model evaluates");
        assert!(
            violations.is_empty(),
            "SerialOp<3> violates the group axioms: {violations:#?}"
        );
    }

    #[test]
    fn series_passes_complete_finite_group_action_model() {
        let operations = SerialOp::<3>::carrier();
        let series = (0..3)
            .flat_map(|left| (0..3).map(move |right| Series::from_values([left, right])))
            .collect::<Vec<Series<3>>>();
        let violations = check_group_action_model("Series<3>", &operations, &series)
            .expect("finite action model evaluates");
        assert!(
            violations.is_empty(),
            "Series<3> violates the group-action axioms: {violations:#?}"
        );
    }

    #[test]
    fn classical_serial_identities_hold() {
        let row = Series::<12>::from_values([0, 2, 7, 3, 11, 5]);
        assert_eq!(row.r().r(), row);
        assert_eq!(row.t(0), row);
        assert_eq!(row.i(5).i(5), row);
        assert_eq!(
            row.i(5).r(),
            row.act(&SerialOp::inversion(5).op(&SerialOp::retrograde()))
        );
    }

    #[test]
    fn multiplication_by_five_is_cycle_of_fourths_permutation() {
        let aggregate = Series::<12>::from_values(0..12);
        let transformed = aggregate.m(5).expect("five is a unit modulo twelve");
        assert_eq!(
            values(&transformed),
            vec![0, 5, 10, 3, 8, 1, 6, 11, 4, 9, 2, 7]
        );
        let mut sorted = values(&transformed);
        sorted.sort_unstable();
        assert_eq!(sorted, (0..12).collect::<Vec<_>>());
    }

    #[test]
    fn nonunit_multiplication_is_rejected() {
        let row = Series::<12>::from_values(0..12);
        assert_eq!(
            row.m(6),
            Err(SeriesError::NonUnit {
                value: 6,
                modulus: 12
            })
        );
    }

    #[test]
    fn twenty_four_edo_uses_the_same_operations() {
        let row = Series::<24>::from_values([0, 1, 7, 13, 23]);
        assert_eq!(values(&row.t(5)), vec![5, 6, 12, 18, 4]);
        assert_eq!(values(&row.i(0)), vec![0, 23, 17, 11, 1]);
        assert_eq!(values(&row.m(5).unwrap()), vec![0, 5, 11, 17, 19]);
    }
}
