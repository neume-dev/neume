//! Multiplicative-rational density levels as a certified group action.

use neume_core::Ticks;

use crate::instances::free_abelian::FreeAbelian;
use crate::laws::ValueRoundTrip;
use crate::traits::GroupAction;

/// A cycle-anchored timing point carrying powers of two and three.
///
/// The exponent coordinates encode the exact rational density factor
/// `2^a * 3^b`; `anchor_tick` is deliberately invariant under the action.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DensityPoint {
    anchor_tick: Ticks,
    exponents: [i64; 2],
}

impl DensityPoint {
    /// Construct a density point at an invariant cycle anchor.
    #[must_use]
    pub const fn new(anchor_tick: Ticks, exponents: [i64; 2]) -> Self {
        Self {
            anchor_tick,
            exponents,
        }
    }

    /// Invariant cycle anchor.
    #[must_use]
    pub const fn anchor_tick(&self) -> Ticks {
        self.anchor_tick
    }

    /// Powers of the generators `(2, 3)`.
    #[must_use]
    pub const fn exponents(&self) -> &[i64; 2] {
        &self.exponents
    }

    /// Exact density factor as `f64` for runtime timing.
    #[must_use]
    pub fn factor(&self) -> f64 {
        2.0_f64.powi(self.exponents[0] as i32) * 3.0_f64.powi(self.exponents[1] as i32)
    }
}

impl GroupAction<FreeAbelian<2>> for DensityPoint {
    fn act(&self, change: &FreeAbelian<2>) -> Self {
        let coordinates = change.coords();
        Self::new(
            self.anchor_tick,
            [
                self.exponents[0].wrapping_add(coordinates[0]),
                self.exponents[1].wrapping_add(coordinates[1]),
            ],
        )
    }
}

impl ValueRoundTrip for DensityPoint {
    fn to_modelvalue(&self) -> panproto_gat::ModelValue {
        panproto_gat::ModelValue::List(vec![
            panproto_gat::ModelValue::Int(self.anchor_tick),
            panproto_gat::ModelValue::Int(self.exponents[0]),
            panproto_gat::ModelValue::Int(self.exponents[1]),
        ])
    }

    fn from_modelvalue(value: &panproto_gat::ModelValue) -> Result<Self, String> {
        match value {
            panproto_gat::ModelValue::List(values) if values.len() == 3 => {
                let integer = |index: usize| match values[index] {
                    panproto_gat::ModelValue::Int(value) => Ok(value),
                    ref other => Err(format!("expected Int at index {index}, got {other:?}")),
                };
                Ok(Self::new(integer(0)?, [integer(1)?, integer(2)?]))
            }
            other => Err(format!(
                "DensityPoint::from_modelvalue expected a three-integer list, got {other:?}"
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::laws::check_group_action_model;

    #[test]
    fn density_action_passes_panproto_group_action_model() {
        let group = FreeAbelian::<2>::box_carrier(1);
        let points = (-1..=1)
            .flat_map(|a| (-1..=1).map(move |b| DensityPoint::new(480, [a, b])))
            .collect::<Vec<_>>();
        let violations =
            check_group_action_model("DensityAction", &group, &points).expect("model evaluates");
        assert!(
            violations.is_empty(),
            "density action violates group-action laws: {violations:#?}"
        );
    }

    #[test]
    fn density_action_preserves_cycle_anchor() {
        let point = DensityPoint::new(960, [0, 0]);
        for change in FreeAbelian::<2>::box_carrier(2) {
            assert_eq!(point.act(&change).anchor_tick(), 960);
        }
    }
}
