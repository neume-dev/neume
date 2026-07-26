//! The free abelian group `Z^RANK` of rank `RANK`.
//!
//! Elements are `RANK`-tuples of `i64` integers. Operation is componentwise
//! addition; identity is the zero tuple; inverse is componentwise negation.
//! Generators are the `RANK` standard basis vectors `e_i = (0, ..., 0, 1, 0, ..., 0)`.
//!
//! ## Music context
//!
//! Used as the just-intonation lattice in neume. Each rank corresponds to a
//! prime in the harmonic series (typically 2, 3, 5, optionally 7, 11, ...).
//! A frequency ratio `n/d` written in lowest terms factors uniquely as
//! `prod_p p^k_p`; the lattice point is the vector `(k_2, k_3, k_5, ...)`.
//! Tenney's harmonic-distance metric `sum_i |k_i| * log(p_i)` lives on this
//! lattice but is a metric structure orthogonal to the group structure and is
//! attached at the recipe level, not here.
//!
//! Octave equivalence is the quotient `Z^RANK / <(1, 0, 0, ..., 0)>` and is
//! also a separate, recipe-level concern. The bare `FreeAbelian` carries no
//! such quotient.

use crate::traits::{AbelianGroup, Group, GroupAction};

/// Elements of `Z^RANK`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FreeAbelian<const RANK: usize> {
    coords: [i64; RANK],
}

impl<const RANK: usize> FreeAbelian<RANK> {
    /// Construct from coordinates.
    #[must_use]
    pub const fn from_coords(coords: [i64; RANK]) -> Self {
        Self { coords }
    }

    /// Borrow the coordinates.
    #[must_use]
    pub const fn coords(&self) -> &[i64; RANK] {
        &self.coords
    }

    /// The `i`-th standard basis vector `e_i`. Panics if `i >= RANK`.
    #[must_use]
    pub fn basis(i: usize) -> Self {
        assert!(i < RANK, "basis index {i} out of bounds for rank {RANK}");
        let mut coords = [0_i64; RANK];
        coords[i] = 1;
        Self { coords }
    }

    /// All integer points whose coordinates are within `[-bound, bound]` in
    /// every component. Used by tests to provide a finite sub-carrier for
    /// `check_model`; the full group is infinite.
    #[must_use]
    pub fn box_carrier(bound: i64) -> Vec<Self> {
        let size = (2 * bound + 1) as usize;
        let total = size.pow(RANK as u32);
        let mut out = Vec::with_capacity(total);
        let mut idx = vec![0_usize; RANK];
        for _ in 0..total {
            let mut coords = [0_i64; RANK];
            for (k, c) in coords.iter_mut().enumerate() {
                *c = idx[k] as i64 - bound;
            }
            out.push(Self { coords });
            // Increment idx as a base-`size` counter.
            for digit in idx.iter_mut().take(RANK) {
                *digit += 1;
                if *digit < size {
                    break;
                }
                *digit = 0;
            }
        }
        out
    }
}

impl<const RANK: usize> Group for FreeAbelian<RANK> {
    #[inline]
    fn identity() -> Self {
        Self {
            coords: [0_i64; RANK],
        }
    }

    #[inline]
    fn op(&self, other: &Self) -> Self {
        let mut coords = [0_i64; RANK];
        for (index, coordinate) in coords.iter_mut().enumerate() {
            *coordinate = self.coords[index].wrapping_add(other.coords[index]);
        }
        Self { coords }
    }

    #[inline]
    fn inverse(&self) -> Self {
        let mut coords = [0_i64; RANK];
        for (coordinate, source) in coords.iter_mut().zip(&self.coords) {
            *coordinate = source.wrapping_neg();
        }
        Self { coords }
    }

    fn to_value(&self) -> panproto_gat::ModelValue {
        panproto_gat::ModelValue::List(
            self.coords
                .iter()
                .map(|c| panproto_gat::ModelValue::Int(*c))
                .collect(),
        )
    }

    fn from_value(v: &panproto_gat::ModelValue) -> Result<Self, String> {
        match v {
            panproto_gat::ModelValue::List(items) => {
                if items.len() != RANK {
                    return Err(format!(
                        "FreeAbelian<{RANK}>::from_value: expected list of {RANK}, got {}",
                        items.len()
                    ));
                }
                let mut coords = [0_i64; RANK];
                for (i, item) in items.iter().enumerate() {
                    match item {
                        panproto_gat::ModelValue::Int(n) => coords[i] = *n,
                        other => {
                            return Err(format!(
                                "FreeAbelian<{RANK}>::from_value: expected Int at index {i}, got {other:?}"
                            ));
                        }
                    }
                }
                Ok(Self { coords })
            }
            other => Err(format!(
                "FreeAbelian<{RANK}>::from_value: expected List, got {other:?}"
            )),
        }
    }
}

impl<const RANK: usize> AbelianGroup for FreeAbelian<RANK> {
    fn generators() -> Vec<Self> {
        (0..RANK).map(Self::basis).collect()
    }
}

impl<const RANK: usize> GroupAction<FreeAbelian<RANK>> for FreeAbelian<RANK> {
    fn act(&self, g: &FreeAbelian<RANK>) -> Self {
        self.op(g)
    }
}

// FreeAbelian inherits ValueRoundTrip from the blanket Group impl in laws.rs.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addition_is_componentwise() {
        let a = FreeAbelian::<3>::from_coords([1, 2, 3]);
        let b = FreeAbelian::<3>::from_coords([4, -1, 0]);
        let s = a.op(&b);
        assert_eq!(s.coords(), &[5, 1, 3]);
    }

    #[test]
    fn inverse_negates_componentwise() {
        let a = FreeAbelian::<2>::from_coords([3, -7]);
        assert_eq!(a.inverse().coords(), &[-3, 7]);
        assert_eq!(a.op(&a.inverse()), FreeAbelian::<2>::identity());
    }

    #[test]
    fn generators_are_basis() {
        let gens = FreeAbelian::<3>::generators();
        assert_eq!(gens.len(), 3);
        assert_eq!(gens[0].coords(), &[1, 0, 0]);
        assert_eq!(gens[1].coords(), &[0, 1, 0]);
        assert_eq!(gens[2].coords(), &[0, 0, 1]);
    }

    #[test]
    fn box_carrier_has_correct_cardinality() {
        let c = FreeAbelian::<2>::box_carrier(2);
        assert_eq!(c.len(), 5 * 5);
        let c3 = FreeAbelian::<3>::box_carrier(1);
        assert_eq!(c3.len(), 3 * 3 * 3);
    }

    #[test]
    fn value_round_trip() {
        let a = FreeAbelian::<4>::from_coords([1, -2, 3, -4]);
        let v = a.to_value();
        let a2 = FreeAbelian::<4>::from_value(&v).unwrap();
        assert_eq!(a, a2);
    }
}
