//! The identity bundle-section merge on integer carriers.
//!
//! `Genre = Bundle = i64`; `lift = project = identity`; both merges are
//! `max`.
//!
//! - `section_retraction` reduces to `id(id(g)) = g`.
//! - `merge_preservation` reduces to `id(max(g1, g2)) = max(id(g1), id(g2))`,
//!   which is also universally true since `max` is well-defined and `id`
//!   commutes with every operation.
//!
//! `check_model` enumerates the supplied carrier exhaustively, so a passing
//! certification confirms both axioms over every assignment from the carrier.
//!
//! This instance also serves as the minimal sanity test: any bundle-section merge impl
//! that fails on the identity case is structurally broken.

use crate::laws::BundleSectionMerge;

/// Marker for the identity bundle-section merge.
#[derive(Debug, Default, Clone, Copy)]
pub struct IdentitySectionMerge;

impl BundleSectionMerge for IdentitySectionMerge {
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

    fn merge_genre(a: &Self::Genre, b: &Self::Genre) -> Self::Genre {
        (*a).max(*b)
    }

    fn merge_bundle(a: &Self::Bundle, b: &Self::Bundle) -> Self::Bundle {
        (*a).max(*b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn section_retraction_is_identity() {
        for g in -2..=2_i64 {
            assert_eq!(
                IdentitySectionMerge::project(&IdentitySectionMerge::lift(&g).unwrap()),
                g
            );
        }
    }

    #[test]
    fn merge_max_is_commutative_and_idempotent() {
        for a in -2..=2_i64 {
            for b in -2..=2_i64 {
                assert_eq!(
                    IdentitySectionMerge::merge_genre(&a, &b),
                    IdentitySectionMerge::merge_genre(&b, &a)
                );
                assert_eq!(IdentitySectionMerge::merge_genre(&a, &a), a);
            }
        }
    }

    #[test]
    fn lift_preserves_merge() {
        for a in -2..=2_i64 {
            for b in -2..=2_i64 {
                let lhs =
                    IdentitySectionMerge::lift(&IdentitySectionMerge::merge_genre(&a, &b)).unwrap();
                let rhs = IdentitySectionMerge::merge_bundle(
                    &IdentitySectionMerge::lift(&a).unwrap(),
                    &IdentitySectionMerge::lift(&b).unwrap(),
                );
                assert_eq!(lhs, rhs);
            }
        }
    }

    use crate::laws::check_section_merge_model;
    use proptest::prelude::*;

    proptest! {
        /// The bundle-section merge `check_model` bridge certifies the identity
        /// bundle-section merge on any randomly drawn finite carrier. Every carrier
        /// of `i64` is closed under `lift`/`project` (both identity) and
        /// under the `max` merges (`max(a, b)` is always one of its
        /// operands), so `check_model` enumerates section retraction and
        /// merge-preservation axioms exhaustively and finds no
        /// violation. This is the harness the crate docs promise:
        /// `check_section_merge_model` run over property-generated carriers.
        #[test]
        fn identity_section_merge_certifies_on_random_carrier(
            raw in prop::collection::vec(-20_i64..20, 1..8),
        ) {
            let mut carrier: Vec<i64> = raw;
            carrier.sort_unstable();
            carrier.dedup();
            let violations = check_section_merge_model::<IdentitySectionMerge>(
                "IdentitySectionMerge-random-carrier",
                &carrier,
                &carrier,
            )
            .expect("check_model evaluation");
            prop_assert!(
                violations.is_empty(),
                "bundle-section merge axioms violated on {carrier:?}: {violations:#?}"
            );
        }
    }
}
