//! The identity fibration on integer carriers.
//!
//! `Genre = Bundle = i64`; `lift = project = identity`; the two pushouts are
//! both `max`. This is a *trivial* fibration in the sense that the total
//! category equals the base, but it is non-trivial as a `check_model` witness:
//!
//! - `round_trip` reduces to `id(id(g)) = g`, which is universally true.
//! - `colimit_preservation` reduces to `id(max(g1, g2)) = max(id(g1), id(g2))`,
//!   which is also universally true since `max` is well-defined and `id`
//!   commutes with every operation.
//!
//! `check_model` enumerates the supplied carrier exhaustively, so a passing
//! certification confirms both axioms over every assignment from the carrier.
//!
//! This instance also serves as the minimal sanity test: any fibration impl
//! that fails on the identity case is structurally broken.

use crate::laws::FibrationValueRoundTrip;

/// Marker for the identity fibration.
#[derive(Debug, Default, Clone, Copy)]
pub struct IdentityFibration;

impl FibrationValueRoundTrip for IdentityFibration {
    type Genre = i64;
    type Bundle = i64;
    type LiftError = std::convert::Infallible;

    fn genre_to_value(g: &Self::Genre) -> panproto_gat::ModelValue {
        panproto_gat::ModelValue::Int(*g)
    }

    fn genre_from_value(v: &panproto_gat::ModelValue) -> Result<Self::Genre, String> {
        match v {
            panproto_gat::ModelValue::Int(n) => Ok(*n),
            other => Err(format!("Genre: expected Int, got {other:?}")),
        }
    }

    fn bundle_to_value(b: &Self::Bundle) -> panproto_gat::ModelValue {
        panproto_gat::ModelValue::Int(*b)
    }

    fn bundle_from_value(v: &panproto_gat::ModelValue) -> Result<Self::Bundle, String> {
        match v {
            panproto_gat::ModelValue::Int(n) => Ok(*n),
            other => Err(format!("Bundle: expected Int, got {other:?}")),
        }
    }

    fn lift(g: &Self::Genre) -> Result<Self::Bundle, Self::LiftError> {
        Ok(*g)
    }

    fn project(b: &Self::Bundle) -> Self::Genre {
        *b
    }

    fn pushout_genre(a: &Self::Genre, b: &Self::Genre) -> Self::Genre {
        (*a).max(*b)
    }

    fn pushout_bundle(a: &Self::Bundle, b: &Self::Bundle) -> Self::Bundle {
        (*a).max(*b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_is_identity() {
        for g in -2..=2_i64 {
            assert_eq!(
                IdentityFibration::project(&IdentityFibration::lift(&g).unwrap()),
                g
            );
        }
    }

    #[test]
    fn pushout_max_is_commutative_and_idempotent() {
        for a in -2..=2_i64 {
            for b in -2..=2_i64 {
                assert_eq!(
                    IdentityFibration::pushout_genre(&a, &b),
                    IdentityFibration::pushout_genre(&b, &a)
                );
                assert_eq!(IdentityFibration::pushout_genre(&a, &a), a);
            }
        }
    }

    #[test]
    fn lift_commutes_with_pushout() {
        for a in -2..=2_i64 {
            for b in -2..=2_i64 {
                let lhs =
                    IdentityFibration::lift(&IdentityFibration::pushout_genre(&a, &b)).unwrap();
                let rhs = IdentityFibration::pushout_bundle(
                    &IdentityFibration::lift(&a).unwrap(),
                    &IdentityFibration::lift(&b).unwrap(),
                );
                assert_eq!(lhs, rhs);
            }
        }
    }

    use crate::laws::check_fibration_model;
    use proptest::prelude::*;

    proptest! {
        /// The fibration `check_model` bridge certifies the identity
        /// fibration on any randomly drawn finite carrier. Every carrier
        /// of `i64` is closed under `lift`/`project` (both identity) and
        /// under the `max` pushouts (`max(a, b)` is always one of its
        /// operands), so `check_model` enumerates the round-trip and
        /// colimit-preservation axioms exhaustively and finds no
        /// violation. This is the harness the crate docs promise:
        /// `check_fibration_model` run over property-generated carriers.
        #[test]
        fn identity_fibration_certifies_on_random_carrier(
            raw in prop::collection::vec(-20_i64..20, 1..8),
        ) {
            let mut carrier: Vec<i64> = raw;
            carrier.sort_unstable();
            carrier.dedup();
            let violations = check_fibration_model::<IdentityFibration>(
                "IdentityFibration-random-carrier",
                &carrier,
                &carrier,
            )
            .expect("check_model evaluation");
            prop_assert!(
                violations.is_empty(),
                "fibration axioms violated on {carrier:?}: {violations:#?}"
            );
        }
    }
}
