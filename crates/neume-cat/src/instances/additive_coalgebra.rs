//! A bounded coalgebra for an additive prefix process.
//!
//! `AdditiveCoalgebra<CAP, GROW>` emits a prefix length and advances it by
//! `GROW`, saturating at `CAP`. Saturation gives the musical process a stable
//! terminal state and gives model checking a complete finite carrier.

use panproto_gat::ModelValue;

use crate::laws::ValueRoundTrip;
use crate::traits::Coalgebra;

/// Prefix length bounded by the const-generic capacity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PrefixLength<const CAP: u32>(u32);

impl<const CAP: u32> PrefixLength<CAP> {
    /// Construct a prefix length, saturating at `CAP`.
    #[must_use]
    pub const fn new(length: u32) -> Self {
        Self(if length > CAP { CAP } else { length })
    }

    /// Return the represented prefix length.
    #[must_use]
    pub const fn get(self) -> u32 {
        self.0
    }

    /// Enumerate the complete carrier `0..=CAP`.
    #[must_use]
    pub fn carrier() -> Vec<Self> {
        (0..=CAP).map(Self::new).collect()
    }
}

impl<const CAP: u32> ValueRoundTrip for PrefixLength<CAP> {
    fn to_modelvalue(&self) -> ModelValue {
        ModelValue::Int(i64::from(self.0))
    }

    fn from_modelvalue(value: &ModelValue) -> Result<Self, String> {
        match value {
            ModelValue::Int(length) => {
                let non_negative = u32::try_from(*length).map_err(|_| {
                    format!("PrefixLength<{CAP}>: expected a non-negative integer, got {length}")
                })?;
                Ok(Self::new(non_negative))
            }
            other => Err(format!(
                "PrefixLength<{CAP}>: expected an integer, got {other:?}"
            )),
        }
    }
}

/// One observation of the additive prefix stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AdditiveObservation<const CAP: u32> {
    /// Prefix length emitted at the current step.
    pub head: PrefixLength<CAP>,
    /// Prefix length carried into the next step.
    pub tail: PrefixLength<CAP>,
}

impl<const CAP: u32> AdditiveObservation<CAP> {
    /// Enumerate the complete `(CAP + 1)^2` observation carrier.
    #[must_use]
    pub fn carrier() -> Vec<Self> {
        PrefixLength::<CAP>::carrier()
            .into_iter()
            .flat_map(|head| {
                PrefixLength::<CAP>::carrier()
                    .into_iter()
                    .map(move |tail| Self { head, tail })
            })
            .collect()
    }
}

impl<const CAP: u32> ValueRoundTrip for AdditiveObservation<CAP> {
    fn to_modelvalue(&self) -> ModelValue {
        ModelValue::List(vec![self.head.to_modelvalue(), self.tail.to_modelvalue()])
    }

    fn from_modelvalue(value: &ModelValue) -> Result<Self, String> {
        match value {
            ModelValue::List(items) if items.len() == 2 => Ok(Self {
                head: PrefixLength::<CAP>::from_modelvalue(&items[0])?,
                tail: PrefixLength::<CAP>::from_modelvalue(&items[1])?,
            }),
            other => Err(format!(
                "AdditiveObservation<{CAP}>: expected a two-element list, got {other:?}"
            )),
        }
    }
}

/// Prefix growth by `GROW`, bounded and then held at `CAP`.
#[derive(Debug, Default, Clone, Copy)]
pub struct AdditiveCoalgebra<const CAP: u32, const GROW: u32>;

impl<const CAP: u32, const GROW: u32> Coalgebra for AdditiveCoalgebra<CAP, GROW> {
    type X = PrefixLength<CAP>;
    type FX = AdditiveObservation<CAP>;

    fn c(state: &Self::X) -> Self::FX {
        Self::FX {
            head: *state,
            tail: PrefixLength::new(state.get().saturating_add(GROW)),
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
    fn additive_coalgebra_satisfies_coalgebra_axioms() {
        type Prefix8By2 = AdditiveCoalgebra<8, 2>;

        let violations = check_coalgebra_model(
            "AdditiveCoalgebra<8,2>",
            &PrefixLength::<8>::carrier(),
            &AdditiveObservation::<8>::carrier(),
            Prefix8By2::c,
            Prefix8By2::head,
            Prefix8By2::tail,
            Prefix8By2::step,
        )
        .expect("finite additive model should be well formed");

        assert!(
            violations.is_empty(),
            "additive coalgebra violates its theory: {violations:#?}"
        );
    }

    #[test]
    fn additive_coalgebra_saturates_at_its_capacity() {
        type Prefix5By2 = AdditiveCoalgebra<5, 2>;

        let mut state = PrefixLength::<5>::new(1);
        let observed = (0..5)
            .map(|_| {
                let current = state.get();
                state = Prefix5By2::step(&state);
                current
            })
            .collect::<Vec<_>>();

        assert_eq!(observed, vec![1, 3, 5, 5, 5]);
    }
}
