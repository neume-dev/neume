//! Bounded positive and deliberate-negative operad law checks.

use neume_cat::Operad;
use neume_cat::instances::ensemble_operad::{EnsembleOp, EnsembleOperad};
use neume_cat::instances::temporal_media::{TemporalMedia, Tree};
use neume_cat::law_test::{ExpectedOutcome, LawTestCoverage, LawTestPlan, LawTestScope};
use neume_cat::operad::{
    ColoredOperad, ColoredOperadLaw, OperationProfile, check_bounded_colored_operad_laws,
    check_bounded_operad_laws,
};
use neume_cat::registration::StableKey;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Endpoint {
    Source,
    Target,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct UnaryPath {
    input: Endpoint,
    output: Endpoint,
}

struct CompleteUnaryPaths;

impl ColoredOperad for CompleteUnaryPaths {
    type Color = Endpoint;
    type Op = UnaryPath;

    fn profile(operation: &Self::Op) -> OperationProfile<Self::Color> {
        OperationProfile::new(vec![operation.input], operation.output)
    }

    fn identity(color: &Self::Color) -> Self::Op {
        UnaryPath {
            input: *color,
            output: *color,
        }
    }

    fn compose(outer: &Self::Op, inners: &[Self::Op]) -> Option<Self::Op> {
        let [inner] = inners else {
            return None;
        };
        (inner.output == outer.input).then_some(UnaryPath {
            input: inner.input,
            output: outer.output,
        })
    }
}

struct UntypedUnaryPaths;

impl ColoredOperad for UntypedUnaryPaths {
    type Color = Endpoint;
    type Op = UnaryPath;

    fn profile(operation: &Self::Op) -> OperationProfile<Self::Color> {
        CompleteUnaryPaths::profile(operation)
    }

    fn identity(color: &Self::Color) -> Self::Op {
        CompleteUnaryPaths::identity(color)
    }

    fn compose(outer: &Self::Op, inners: &[Self::Op]) -> Option<Self::Op> {
        let [inner] = inners else {
            return None;
        };
        Some(UnaryPath {
            input: inner.input,
            output: outer.output,
        })
    }
}

struct ClaimedTemporalMediaOperad;

impl Operad for ClaimedTemporalMediaOperad {
    type Op = Tree;

    fn arity(operation: &Self::Op) -> usize {
        TemporalMedia::arity(operation)
    }

    fn id() -> Self::Op {
        TemporalMedia::identity()
    }

    fn compose(outer: &Self::Op, inners: &[Self::Op]) -> Self::Op {
        TemporalMedia::substitute(outer, inners).expect("checker supplies matching arity")
    }
}

fn colors() -> [Endpoint; 2] {
    [Endpoint::Source, Endpoint::Target]
}

fn complete_paths() -> [UnaryPath; 4] {
    [
        UnaryPath {
            input: Endpoint::Source,
            output: Endpoint::Source,
        },
        UnaryPath {
            input: Endpoint::Source,
            output: Endpoint::Target,
        },
        UnaryPath {
            input: Endpoint::Target,
            output: Endpoint::Source,
        },
        UnaryPath {
            input: Endpoint::Target,
            output: Endpoint::Target,
        },
    ]
}

#[test]
fn complete_finite_colored_operad_has_per_color_identities_and_typed_domain() {
    let check =
        check_bounded_colored_operad_laws::<CompleteUnaryPaths>(&colors(), &complete_paths());
    assert!(
        check.is_success(),
        "complete unary colored operad failed: {:#?}",
        check.violations
    );
    assert!(check.checked_assignments > 0);

    let mut plan = LawTestPlan::new();
    plan.check_algebraic(
        StableKey::new("complete_unary_colored_operad").unwrap(),
        LawTestScope::complete_finite(
            StableKey::new("two_colors_four_operations").unwrap(),
            colors().len() + complete_paths().len(),
            check.checked_assignments,
        )
        .unwrap(),
        ExpectedOutcome::Pass,
        || check.violations,
    )
    .unwrap();
    let report = plan.finish().unwrap();
    assert_eq!(report.coverage(), LawTestCoverage::ExhaustiveCompleteFinite);
}

#[test]
fn existing_uncolored_operad_uses_the_same_heterogeneous_checker() {
    let pair = EnsembleOp::scheme("pair", ["left", "right"]).unwrap();
    let operations = [EnsembleOp::Slot, pair];
    let check = check_bounded_operad_laws::<EnsembleOperad>(&operations);
    assert!(
        check.is_success(),
        "bounded heterogeneous ensemble substitution failed: {:#?}",
        check.violations
    );

    let mut plan = LawTestPlan::new();
    plan.check_algebraic(
        StableKey::new("ensemble_heterogeneous_substitution").unwrap(),
        LawTestScope::bounded(
            StableKey::new("slot_and_binary_pair").unwrap(),
            "all heterogeneous substitutions generated from slot and one binary pair",
            operations.len(),
            check.checked_assignments,
        )
        .unwrap(),
        ExpectedOutcome::Pass,
        || check.violations,
    )
    .unwrap();
    assert_eq!(
        plan.finish().unwrap().coverage(),
        LawTestCoverage::NonExhaustive
    );
}

#[test]
fn ill_typed_substitution_is_a_named_negative_violation() {
    let check =
        check_bounded_colored_operad_laws::<UntypedUnaryPaths>(&colors(), &complete_paths());
    assert!(check.violations.iter().any(|violation| {
        violation.law == ColoredOperadLaw::CompositionDomain
            && violation.witness.outer.is_some()
            && !violation.witness.middle.is_empty()
    }));

    let mut plan = LawTestPlan::new();
    plan.check_algebraic(
        StableKey::new("untyped_unary_paths").unwrap(),
        LawTestScope::complete_finite(
            StableKey::new("two_colors_four_operations").unwrap(),
            colors().len() + complete_paths().len(),
            check.checked_assignments,
        )
        .unwrap(),
        ExpectedOutcome::Violation,
        || check.violations,
    )
    .unwrap();
    let report = plan.finish().unwrap();
    let domain = report.entries()[0]
        .violations
        .iter()
        .find(|violation| violation.law.as_str() == "operad_composition_domain")
        .expect("negative model must retain its exact domain witness");
    assert!(domain.witness.iter().any(|part| part.name == "outer"));
    assert!(domain.witness.iter().any(|part| part.name == "middle"));
}

#[test]
fn empty_operad_carriers_fail_instead_of_passing_vacuously() {
    let check = check_bounded_colored_operad_laws::<CompleteUnaryPaths>(&[], &[]);
    assert_eq!(check.violations.len(), 2);
    assert!(
        check
            .violations
            .iter()
            .any(|violation| { violation.law == ColoredOperadLaw::NonEmptyColorCarrier })
    );
    assert!(
        check
            .violations
            .iter()
            .any(|violation| { violation.law == ColoredOperadLaw::NonEmptyOperationCarrier })
    );
}

#[test]
fn temporal_media_is_not_misregistered_as_a_one_color_operad() {
    let operations = [
        Tree::Hole,
        Tree::LeafA,
        Tree::LeafB,
        Tree::LeafC,
        Tree::Seq(Box::new(Tree::Hole), Box::new(Tree::Hole)),
        Tree::Par(Box::new(Tree::Hole), Box::new(Tree::Hole)),
    ];
    let check = check_bounded_operad_laws::<ClaimedTemporalMediaOperad>(&operations);
    let associativity = check
        .violations
        .iter()
        .find(|violation| violation.law == ColoredOperadLaw::Associativity)
        .expect("mixed parallel normalization must expose the positional mismatch");
    assert!(associativity.witness.outer.is_some());
    assert!(!associativity.witness.middle.is_empty());
    assert!(!associativity.witness.inner.is_empty());
}
