//! The cyclic group `Z/nZ`.
//!
//! Carrier `{0, 1, ..., n-1}`; operation is addition mod `n`; inverse is negation
//! mod `n`. Used as the interval group of every `n`-EDO pitch space.

use crate::traits::Group;

/// The cyclic group `Z/NZ` parameterized at the type level.
///
/// The invariant `0 <= value < N` is maintained by every constructor and by
/// every method that returns a `Zn<N>`. Calls to [`Self::new`] reduce the input
/// mod `N`; `N == 0` is forbidden at compile time (stable Rust lacks a
/// `where` clause on const generics with the necessary expressivity, so we
/// panic in [`Self::new`] for `N == 0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Zn<const N: u32> {
    value: u32,
}

impl<const N: u32> Zn<N> {
    /// Construct from a `u32`, reducing mod `N`. Panics if `N == 0`.
    #[must_use]
    pub const fn new(value: u32) -> Self {
        assert!(N != 0, "Zn<0> has no elements");
        Self { value: value % N }
    }

    /// Construct from a signed integer, reducing mod `N`. Panics if `N == 0`.
    #[must_use]
    pub fn from_i64(value: i64) -> Self {
        assert!(N != 0, "Zn<0> has no elements");
        let n = i64::from(N);
        let r = ((value % n) + n) % n;
        Self { value: r as u32 }
    }

    /// The underlying representative in `[0, N)`.
    #[must_use]
    pub const fn value(self) -> u32 {
        self.value
    }

    /// The modulus.
    #[must_use]
    pub const fn modulus() -> u32 {
        N
    }

    /// Enumerate the carrier set as a `Vec`.
    #[must_use]
    pub fn carrier() -> Vec<Self> {
        (0..N).map(Self::new).collect()
    }
}

impl<const N: u32> Group for Zn<N> {
    #[inline]
    fn identity() -> Self {
        Self::new(0)
    }

    #[inline]
    fn op(&self, other: &Self) -> Self {
        Self::new(self.value + other.value)
    }

    #[inline]
    fn inverse(&self) -> Self {
        Self::new(N - self.value % N)
    }

    fn to_value(&self) -> panproto_gat::ModelValue {
        panproto_gat::ModelValue::Int(i64::from(self.value))
    }

    fn from_value(v: &panproto_gat::ModelValue) -> Result<Self, String> {
        match v {
            panproto_gat::ModelValue::Int(i) => Ok(Self::from_i64(*i)),
            other => Err(format!("Zn<{N}>::from_value: expected Int, got {other:?}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn z12_arithmetic() {
        type Z12 = Zn<12>;
        assert_eq!(Z12::new(7).op(&Z12::new(7)).value(), 2); // 14 mod 12
        assert_eq!(Z12::new(5).inverse().value(), 7); // 12 - 5
        assert_eq!(
            Z12::identity().op(&Z12::new(9)).value(),
            Z12::new(9).value()
        );
        assert_eq!(Z12::new(9).op(&Z12::new(9).inverse()), Z12::identity());
    }

    #[test]
    fn carrier_is_complete() {
        type Z5 = Zn<5>;
        let c = Z5::carrier();
        assert_eq!(c.len(), 5);
        for (i, z) in c.iter().enumerate() {
            assert_eq!(z.value(), i as u32);
        }
    }

    #[test]
    fn value_round_trip() {
        type Z12 = Zn<12>;
        for i in 0..12 {
            let z = Z12::new(i);
            let v = z.to_value();
            let z2 = Z12::from_value(&v).unwrap();
            assert_eq!(z, z2);
        }
    }
}
