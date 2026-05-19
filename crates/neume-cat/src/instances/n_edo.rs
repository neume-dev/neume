//! `N`-tone equal temperament as a [`crate::traits::Gis`] over `Zn<N>`.
//!
//! Pitch classes `{0, 1, ..., N-1}` carry a simply transitive right action by
//! the cyclic group `Zn<N>`. `interval(a, b)` is the unique step offset
//! carrying `a` to `b` mod `N`.
//!
//! This generalizes the historical 12-TET case to arbitrary equal divisions of
//! the octave: 12-EDO (Western chromatic), 19-EDO, 22-EDO (close approximation
//! of 5-limit just), 24-EDO (quartertones), 31-EDO (close to meantone), 53-EDO
//! (close to Pythagorean). The mathematical structure is identical; the cents
//! interpretation `1200 / N` per step is recipe-level metadata.

use crate::instances::zn::Zn;
use crate::laws::ValueRoundTrip;
use crate::traits::{Gis, Group, GroupAction};

/// A pitch class in `N`-EDO, i.e. an element of `Z/NZ` viewed as the orbit space
/// of `Zn<N>` acting on itself by translation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PitchClassN<const N: u32>(Zn<N>);

impl<const N: u32> PitchClassN<N> {
    /// Construct from any `u32`, reducing mod `N`.
    #[must_use]
    pub fn new(pc: u32) -> Self {
        Self(Zn::<N>::new(pc))
    }

    /// The underlying representative in `[0, N)`.
    #[must_use]
    pub fn value(self) -> u32 {
        self.0.value()
    }

    /// All `N` pitch classes in canonical order.
    #[must_use]
    pub fn carrier() -> Vec<Self> {
        (0..N).map(Self::new).collect()
    }
}

impl<const N: u32> GroupAction<Zn<N>> for PitchClassN<N> {
    #[inline]
    fn act(&self, g: &Zn<N>) -> Self {
        Self(self.0.op(g))
    }
}

impl<const N: u32> ValueRoundTrip for PitchClassN<N> {
    fn to_modelvalue(&self) -> panproto_gat::ModelValue {
        panproto_gat::ModelValue::Int(i64::from(self.value()))
    }

    fn from_modelvalue(v: &panproto_gat::ModelValue) -> Result<Self, String> {
        match v {
            panproto_gat::ModelValue::Int(i) => Ok(Self::new(
                (((*i % i64::from(N)) + i64::from(N)) % i64::from(N)) as u32,
            )),
            other => Err(format!(
                "PitchClassN<{N}>::from_modelvalue: expected Int, got {other:?}"
            )),
        }
    }
}

impl<const N: u32> Gis for PitchClassN<N> {
    type G = Zn<N>;

    #[inline]
    fn interval(a: &Self, b: &Self) -> Zn<N> {
        b.0.op(&a.0.inverse())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn interval_then_translate<const N: u32>() {
        for a in PitchClassN::<N>::carrier() {
            for b in PitchClassN::<N>::carrier() {
                let g = PitchClassN::<N>::interval(&a, &b);
                assert_eq!(PitchClassN::<N>::translate(&a, &g), b);
            }
        }
    }

    #[test]
    fn round_trip_12() {
        interval_then_translate::<12>();
    }

    #[test]
    fn round_trip_19() {
        interval_then_translate::<19>();
    }

    #[test]
    fn round_trip_22() {
        interval_then_translate::<22>();
    }

    #[test]
    fn round_trip_24() {
        interval_then_translate::<24>();
    }
}
