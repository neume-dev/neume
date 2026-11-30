//! Bounded law checks and behavioral tests for the weighted-path algebra.

use std::cmp::Ordering;

use neume_cat::instances::weighted_path::{
    CostPolicy, CostVector, LexicographicPolicy, Natural, PathAlgebra, PathWeight, TieBreakKey,
    TranslationInvariantCostPolicy, WeightedSumPolicy,
};
use neume_cat::laws::{
    WeightedPathValueRoundTrip, check_weighted_path_model, check_weighted_path_semiring_model,
};
use neume_cat::{WeightedPathAlgebra, traits::DistributiveWeightedPathAlgebra};
use panproto_gat::ModelValue;

fn finite<const N: usize>(cost: [u64; N], tie: u64) -> PathWeight<N> {
    PathWeight::reachable(CostVector::new(cost), TieBreakKey::new(tie))
}

#[test]
fn sequential_identity_and_associativity_use_exact_vector_addition() {
    let algebra = PathAlgebra::new(LexicographicPolicy::<2>::standard());
    let a = PathWeight::reachable(
        CostVector::from_naturals([Natural::from(u64::MAX), Natural::from(2)]),
        TieBreakKey::new(1),
    );
    let b = finite([1, 3], 2);
    let c = finite([4, 5], 3);

    assert_eq!(algebra.sequential(&algebra.one(), &a), a);
    assert_eq!(algebra.sequential(&a, &algebra.one()), a);
    assert_eq!(
        algebra.sequential(&algebra.sequential(&a, &b), &c),
        algebra.sequential(&a, &algebra.sequential(&b, &c))
    );

    let combined = algebra.sequential(&a, &b);
    let first = &combined.cost().expect("reachable").components()[0];
    assert!(
        first > &Natural::from(u64::MAX),
        "finite costs must not overflow into an infinity sentinel"
    );
}

#[test]
fn unreachable_is_distinct_from_every_finite_weight_and_absorbs_sequence() {
    let algebra = PathAlgebra::new(LexicographicPolicy::<1>::standard());
    let unreachable = algebra.zero();
    let enormous = PathWeight::reachable(
        CostVector::from_naturals([Natural::from(u64::MAX).plus(&Natural::from(u64::MAX))]),
        TieBreakKey::new(u64::MAX),
    );

    assert_ne!(unreachable, enormous);
    assert!(unreachable.is_unreachable());
    assert!(!enormous.is_unreachable());
    assert_eq!(algebra.compare(&enormous, &unreachable), Ordering::Less);
    assert_eq!(algebra.alternative(&unreachable, &enormous), enormous);
    assert_eq!(algebra.sequential(&unreachable, &enormous), unreachable);
    assert_eq!(algebra.sequential(&enormous, &unreachable), unreachable);
}

#[test]
fn caller_selected_component_priority_changes_the_winner() {
    let first_component = PathAlgebra::new(LexicographicPolicy::new([0, 1]).expect("permutation"));
    let second_component = PathAlgebra::new(LexicographicPolicy::new([1, 0]).expect("permutation"));
    let low_first = finite([1, 9], 0);
    let low_second = finite([2, 0], 0);

    assert_eq!(
        first_component.alternative(&low_first, &low_second),
        low_first
    );
    assert_eq!(
        second_component.alternative(&low_first, &low_second),
        low_second
    );
}

#[test]
fn policy_ties_use_stable_key_then_canonical_cost_order() {
    let algebra = PathAlgebra::new(WeightedSumPolicy::new([1, 1]));
    let earlier = finite([2, 1], 3);
    let later = finite([1, 2], 4);
    assert_eq!(algebra.alternative(&later, &earlier), earlier);
    assert_eq!(algebra.alternative(&earlier, &later), earlier);

    let canonical_left = finite([1, 2], 3);
    let canonical_right = finite([2, 1], 3);
    assert_eq!(
        algebra.alternative(&canonical_left, &canonical_right),
        canonical_left
    );
    assert_eq!(
        algebra.alternative(&canonical_right, &canonical_left),
        canonical_left,
        "argument order must not decide an otherwise exact policy tie"
    );
}

#[test]
fn exact_path_algebra_passes_bounded_base_and_semiring_theories() {
    let algebra = PathAlgebra::new(WeightedSumPolicy::new([2, 1]));
    let carrier = vec![
        algebra.zero(),
        algebra.one(),
        finite([1, 0], 1),
        finite([0, 1], 2),
        finite([2, 3], 4),
    ];

    let base = check_weighted_path_model("weighted paths", &carrier, algebra.clone())
        .expect("structural weights must be representable");
    assert!(base.is_empty(), "base-law violations: {base:#?}");

    let semiring = check_weighted_path_semiring_model(
        "translation-invariant weighted paths",
        &carrier,
        algebra,
    )
    .expect("structural weights must be representable");
    assert!(
        semiring.is_empty(),
        "semiring-law violations: {semiring:#?}"
    );
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BrokenWeight {
    Zero,
    One,
    A,
    B,
}

#[derive(Debug, Clone)]
struct BrokenAssociativity;

impl WeightedPathAlgebra for BrokenAssociativity {
    type Weight = BrokenWeight;

    fn zero(&self) -> Self::Weight {
        BrokenWeight::Zero
    }

    fn one(&self) -> Self::Weight {
        BrokenWeight::One
    }

    fn sequential(&self, left: &Self::Weight, right: &Self::Weight) -> Self::Weight {
        match (*left, *right) {
            (BrokenWeight::Zero, _) | (_, BrokenWeight::Zero) => BrokenWeight::Zero,
            (BrokenWeight::One, value) | (value, BrokenWeight::One) => value,
            (BrokenWeight::A, _) => BrokenWeight::B,
            (BrokenWeight::B, _) => BrokenWeight::A,
        }
    }

    fn alternative(&self, left: &Self::Weight, right: &Self::Weight) -> Self::Weight {
        fn rank(weight: BrokenWeight) -> u8 {
            match weight {
                BrokenWeight::One => 0,
                BrokenWeight::A => 1,
                BrokenWeight::B => 2,
                BrokenWeight::Zero => 3,
            }
        }
        if rank(*left) <= rank(*right) {
            *left
        } else {
            *right
        }
    }
}

impl WeightedPathValueRoundTrip for BrokenAssociativity {
    fn weight_to_value(weight: &Self::Weight) -> ModelValue {
        ModelValue::Int(match weight {
            BrokenWeight::Zero => 0,
            BrokenWeight::One => 1,
            BrokenWeight::A => 2,
            BrokenWeight::B => 3,
        })
    }

    fn weight_from_value(value: &ModelValue) -> Result<Self::Weight, String> {
        match value {
            ModelValue::Int(0) => Ok(BrokenWeight::Zero),
            ModelValue::Int(1) => Ok(BrokenWeight::One),
            ModelValue::Int(2) => Ok(BrokenWeight::A),
            ModelValue::Int(3) => Ok(BrokenWeight::B),
            other => Err(format!("unknown broken weight: {other:?}")),
        }
    }
}

#[test]
fn deliberately_nonassociative_model_reports_named_equation() {
    let carrier = [
        BrokenWeight::Zero,
        BrokenWeight::One,
        BrokenWeight::A,
        BrokenWeight::B,
    ];
    let violations =
        check_weighted_path_model("deliberately nonassociative", &carrier, BrokenAssociativity)
            .expect("broken carrier remains representable");

    assert!(
        violations
            .iter()
            .any(|violation| violation.equation.as_ref() == "sequential_associativity"),
        "{violations:#?}"
    );
}

#[derive(Debug, Clone)]
struct CollapsedInfinity;

impl WeightedPathAlgebra for CollapsedInfinity {
    type Weight = u8;

    fn zero(&self) -> Self::Weight {
        0
    }

    fn one(&self) -> Self::Weight {
        0
    }

    fn sequential(&self, _left: &Self::Weight, _right: &Self::Weight) -> Self::Weight {
        0
    }

    fn alternative(&self, _left: &Self::Weight, _right: &Self::Weight) -> Self::Weight {
        0
    }
}

impl WeightedPathValueRoundTrip for CollapsedInfinity {
    fn weight_to_value(weight: &Self::Weight) -> ModelValue {
        ModelValue::Int(i64::from(*weight))
    }

    fn weight_from_value(value: &ModelValue) -> Result<Self::Weight, String> {
        match value {
            ModelValue::Int(value) => {
                u8::try_from(*value).map_err(|_| format!("invalid collapsed value: {value}"))
            }
            other => Err(format!("invalid collapsed value: {other:?}")),
        }
    }
}

#[test]
fn checker_rejects_collapsing_hard_infeasibility_into_one() {
    let violations = check_weighted_path_model("collapsed infinity", &[0], CollapsedInfinity)
        .expect("collapsed model remains representable");
    assert!(
        violations
            .iter()
            .any(|violation| violation.equation.as_ref() == "zero_distinct_from_one"),
        "{violations:#?}"
    );
}

#[derive(Debug, Clone)]
struct ParityFirstPolicy;

impl CostPolicy<1> for ParityFirstPolicy {
    fn compare(&self, left: &CostVector<1>, right: &CostVector<1>) -> Ordering {
        fn parity(cost: &CostVector<1>) -> bool {
            cost.components()[0].is_odd()
        }
        parity(left)
            .cmp(&parity(right))
            .then_with(|| left.cmp(right))
    }
}

// Deliberately false: adding one changes the parity-first ordering.
impl TranslationInvariantCostPolicy<1> for ParityFirstPolicy {}

#[test]
fn semiring_checker_catches_a_policy_that_lies_about_translation_invariance() {
    let algebra = PathAlgebra::new(ParityFirstPolicy);
    let carrier = vec![
        algebra.zero(),
        algebra.one(),
        finite([1], 0),
        finite([2], 0),
    ];
    let base = check_weighted_path_model("parity base", &carrier, algebra.clone())
        .expect("model remains representable");
    assert!(base.is_empty(), "base laws should still hold: {base:#?}");

    let violations = check_weighted_path_semiring_model("lying parity semiring", &carrier, algebra)
        .expect("model remains representable");
    assert!(
        violations.iter().any(|violation| {
            matches!(
                violation.equation.as_ref(),
                "left_distributivity" | "right_distributivity"
            )
        }),
        "{violations:#?}"
    );
}

fn assert_semiring_marker<A: DistributiveWeightedPathAlgebra>(_algebra: &A) {}

#[test]
fn bundled_translation_invariant_policies_expose_semiring_marker() {
    assert_semiring_marker(&PathAlgebra::new(LexicographicPolicy::<2>::standard()));
    assert_semiring_marker(&PathAlgebra::new(WeightedSumPolicy::new([1, 2])));
}
