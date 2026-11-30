//! A concrete two-level cyclic tower `Z/M Z -> Z/N Z` with `N | M`.
//!
//! Wraps two [`crate::instances::zn::Zn`] groups and the canonical quotient
//! map `x -> x mod N`. Used to instantiate
//! [`crate::theories::cyclic_tower::theory`] for `check_model` certification.

use crate::instances::zn::Zn;
use crate::traits::CyclicTower;
#[cfg(test)]
use crate::traits::Group;

/// Marker carrying the two periods. Provides a static `MultiCyclicTower`-style
/// witness without needing trait dispatch.
#[derive(Debug, Clone, Copy)]
pub struct CyclicTower2<const M: u32, const N: u32>;

impl<const M: u32, const N: u32> CyclicTower2<M, N> {
    /// Compile-time check that `N` divides `M`. Panics at runtime if not.
    /// (Stable Rust does not support the required const-generic divisibility bounds.)
    pub fn assert_divisibility() {
        assert!(
            N > 0 && M.is_multiple_of(N),
            "CyclicTower2: N={N} must divide M={M}"
        );
    }

    /// The canonical quotient `x -> x mod N`.
    #[must_use]
    pub fn quotient(x: &Zn<M>) -> Zn<N> {
        Self::assert_divisibility();
        Zn::<N>::new(x.value() % N)
    }
}

impl<const M: u32, const N: u32> CyclicTower for CyclicTower2<M, N> {
    fn depth(&self) -> usize {
        2
    }

    fn period(&self, level: usize) -> u32 {
        match level {
            0 => M,
            1 => N,
            _ => panic!("CyclicTower2: level {level} out of range"),
        }
    }
}

/// Top-level value (instance of `Zn<M>`) with
/// [`ValueRoundTrip`](crate::laws::ValueRoundTrip) for the model.
pub type Top<const M: u32> = Zn<M>;
/// Bottom-level value (instance of `Zn<N>`) with
/// [`ValueRoundTrip`](crate::laws::ValueRoundTrip) for the model.
pub type Bot<const N: u32> = Zn<N>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotient_is_periodic_reduction() {
        for x in 0..16 {
            let top = Zn::<16>::new(x);
            let bot = CyclicTower2::<16, 4>::quotient(&top);
            assert_eq!(bot.value(), x % 4);
        }
    }

    #[test]
    fn quotient_preserves_identity_and_op() {
        // Verify q(id) = id and q(a + b) = q(a) + q(b) on the full carrier.
        let m_carrier = Zn::<24>::carrier();
        let q = CyclicTower2::<24, 8>::quotient;
        assert_eq!(q(&Zn::<24>::identity()), Zn::<8>::identity());
        for a in &m_carrier {
            for b in &m_carrier {
                let lhs = q(&a.op(b));
                let rhs = q(a).op(&q(b));
                assert_eq!(
                    lhs,
                    rhs,
                    "q homomorphism failed at a={}, b={}",
                    a.value(),
                    b.value()
                );
            }
        }
    }
}
