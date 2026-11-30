//! A finite coalgebra for accumulated cyclic phase.
//!
//! `PhaseCoalgebra<N, STEP>` observes the current offset in `Z/NZ`, then
//! advances it by `STEP`. The const-generic step makes the transition part of
//! the coalgebra rather than mutable ambient state.

use panproto_gat::ModelValue;

use crate::instances::zn::Zn;
use crate::laws::ValueRoundTrip;
use crate::traits::{Coalgebra, Group};

/// One observation of the phase stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PhaseObservation<const N: u32> {
    /// Phase emitted at the current step.
    pub head: Zn<N>,
    /// Phase carried into the next step.
    pub tail: Zn<N>,
}

impl<const N: u32> PhaseObservation<N> {
    /// Enumerate the complete `Z/NZ x Z/NZ` observation carrier.
    #[must_use]
    pub fn carrier() -> Vec<Self> {
        Zn::<N>::carrier()
            .into_iter()
            .flat_map(|head| {
                Zn::<N>::carrier()
                    .into_iter()
                    .map(move |tail| Self { head, tail })
            })
            .collect()
    }
}

impl<const N: u32> ValueRoundTrip for PhaseObservation<N> {
    fn to_modelvalue(&self) -> ModelValue {
        ModelValue::List(vec![self.head.to_value(), self.tail.to_value()])
    }

    fn from_modelvalue(value: &ModelValue) -> Result<Self, String> {
        match value {
            ModelValue::List(items) if items.len() == 2 => Ok(Self {
                head: Zn::<N>::from_value(&items[0])?,
                tail: Zn::<N>::from_value(&items[1])?,
            }),
            other => Err(format!(
                "PhaseObservation<{N}>: expected a two-element list, got {other:?}"
            )),
        }
    }
}

/// Accumulated phase modulo `N`, advancing by `STEP` on every observation.
#[derive(Debug, Default, Clone, Copy)]
pub struct PhaseCoalgebra<const N: u32, const STEP: u32>;

impl<const N: u32, const STEP: u32> Coalgebra for PhaseCoalgebra<N, STEP> {
    type X = Zn<N>;
    type FX = PhaseObservation<N>;

    fn c(state: &Self::X) -> Self::FX {
        Self::FX {
            head: *state,
            tail: state.op(&Zn::<N>::new(STEP)),
        }
    }

    fn head(observation: &Self::FX) -> Self::X {
        observation.head
    }

    fn tail(observation: &Self::FX) -> Self::X {
        observation.tail
    }
}

#[cfg(test)]
mod tests {
    use crate::laws::check_coalgebra_model;

    use super::*;

    #[test]
    fn phase_coalgebra_satisfies_coalgebra_axioms() {
        type Phase12By5 = PhaseCoalgebra<12, 5>;

        let violations = check_coalgebra_model(
            "PhaseCoalgebra<12,5>",
            &Zn::<12>::carrier(),
            &PhaseObservation::<12>::carrier(),
            Phase12By5::c,
            Phase12By5::head,
            Phase12By5::tail,
            Phase12By5::step,
        )
        .expect("finite phase model should be well formed");

        assert!(
            violations.is_empty(),
            "phase coalgebra violates its theory: {violations:#?}"
        );
    }

    #[test]
    fn phase_coalgebra_accumulates_the_declared_step() {
        type Phase16By3 = PhaseCoalgebra<16, 3>;

        let mut state = Zn::<16>::new(0);
        let observed = (0..6)
            .map(|_| {
                let current = state.value();
                state = Phase16By3::step(&state);
                current
            })
            .collect::<Vec<_>>();

        assert_eq!(observed, vec![0, 3, 6, 9, 12, 15]);
        assert_eq!(state.value(), 2);
    }
}
