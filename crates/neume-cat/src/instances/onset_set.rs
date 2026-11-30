//! Boolean onset sets over a finite cyclic phase ring.
//!
//! An [`OnsetSet<N>`] is a subset of `Z/NZ` encoded by one bit per phase.
//! Boolean operations combine rhythmic masks, while [`Zn<N>`] acts by
//! rotating every onset through the same phase offset.

use crate::instances::zn::Zn;
use crate::laws::ValueRoundTrip;
use crate::traits::GroupAction;

/// A subset of the cyclic phase ring `Z/NZ`.
///
/// Phase zero is the least-significant bit. The supported range is
/// `1 <= N <= 64`; construction panics when the const parameter is outside
/// that range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OnsetSet<const N: u32> {
    bits: u64,
}

impl<const N: u32> OnsetSet<N> {
    /// Construct an onset set from a bit mask, discarding bits above phase
    /// `N - 1`.
    #[must_use]
    pub fn new(bits: u64) -> Self {
        Self::assert_valid_modulus();
        Self {
            bits: bits & Self::phase_mask(),
        }
    }

    /// The empty onset set.
    #[must_use]
    pub fn empty() -> Self {
        Self::new(0)
    }

    /// The onset set containing every phase.
    #[must_use]
    pub fn full() -> Self {
        Self::new(Self::phase_mask())
    }

    /// Return the canonical bit-mask representation.
    #[must_use]
    pub const fn bits(self) -> u64 {
        self.bits
    }

    /// Test membership of a phase, reducing the phase modulo `N`.
    #[must_use]
    pub fn contains(self, phase: u32) -> bool {
        Self::assert_valid_modulus();
        self.bits & (1_u64 << (phase % N)) != 0
    }

    /// Rotate all onsets forward by `offset` phases.
    #[must_use]
    pub fn rotate(self, offset: u32) -> Self {
        Self::assert_valid_modulus();
        let by = offset % N;
        if by == 0 {
            return self;
        }
        Self::new((self.bits << by) | (self.bits >> (N - by)))
    }

    /// Boolean union.
    #[must_use]
    pub fn union(self, other: Self) -> Self {
        Self::new(self.bits | other.bits)
    }

    /// Boolean intersection.
    #[must_use]
    pub fn intersect(self, other: Self) -> Self {
        Self::new(self.bits & other.bits)
    }

    /// Complement relative to the complete `N`-phase carrier.
    #[must_use]
    pub fn complement(self) -> Self {
        Self::new(!self.bits)
    }

    fn assert_valid_modulus() {
        assert!(
            (1..=64).contains(&N),
            "OnsetSet<N> requires 1 <= N <= 64, got {N}"
        );
    }

    const fn phase_mask() -> u64 {
        if N >= 64 {
            u64::MAX
        } else if N == 0 {
            0
        } else {
            (1_u64 << N) - 1
        }
    }
}

impl<const N: u32> GroupAction<Zn<N>> for OnsetSet<N> {
    fn act(&self, rotation: &Zn<N>) -> Self {
        self.rotate(rotation.value())
    }
}

impl<const N: u32> ValueRoundTrip for OnsetSet<N> {
    fn to_modelvalue(&self) -> panproto_gat::ModelValue {
        // ModelValue has no unsigned integer variant. The `as` conversion is
        // a lossless two's-complement encoding across the complete u64 range.
        panproto_gat::ModelValue::Int(self.bits as i64)
    }

    fn from_modelvalue(value: &panproto_gat::ModelValue) -> Result<Self, String> {
        match value {
            panproto_gat::ModelValue::Int(bits) => Ok(Self::new(*bits as u64)),
            other => Err(format!(
                "OnsetSet<{N}>::from_modelvalue: expected Int, got {other:?}"
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::laws::check_group_action_model;

    #[test]
    fn onset_set_8_passes_complete_group_action_model() {
        let rotations = Zn::<8>::carrier();
        let subsets = (0_u64..(1_u64 << 8))
            .map(OnsetSet::<8>::new)
            .collect::<Vec<_>>();
        let violations =
            check_group_action_model("OnsetSet<8>", &rotations, &subsets).expect("model evaluates");
        assert!(
            violations.is_empty(),
            "OnsetSet<8> violates the group-action axioms: {violations:#?}"
        );
    }

    #[test]
    fn rotation_composes_by_offset_addition() {
        let set = OnsetSet::<8>::new(0b0100_1001);
        assert_eq!(set.rotate(3).rotate(6), set.rotate(9));
        assert_eq!(set.act(&Zn::new(3)).act(&Zn::new(6)), set.rotate(9));
    }

    #[test]
    fn boolean_operations_stay_inside_the_phase_ring() {
        let a = OnsetSet::<8>::new(0b0000_1011);
        let b = OnsetSet::<8>::new(0b0000_1100);
        assert_eq!(a.union(b).bits(), 0b0000_1111);
        assert_eq!(a.intersect(b).bits(), 0b0000_1000);
        assert_eq!(a.complement().complement(), a);
        assert_eq!(OnsetSet::<8>::full().complement(), OnsetSet::empty());
    }

    #[test]
    fn sixty_four_phase_masks_round_trip_without_losing_the_high_bit() {
        let set = OnsetSet::<64>::new(1_u64 << 63);
        let encoded = set.to_modelvalue();
        assert_eq!(OnsetSet::<64>::from_modelvalue(&encoded), Ok(set));
        assert_eq!(set.rotate(1).bits(), 1);
    }
}
