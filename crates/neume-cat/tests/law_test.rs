//! Unified law-test harness used by a test-defined external package model.

use std::convert::Infallible;

use neume_cat::Category;
use neume_cat::instances::indiscrete_groupoid::{
    IndiscreteGroupoid, Mor as IndiscreteMor, Obj as IndiscreteObj,
};
use neume_cat::instances::zn::Zn;
use neume_cat::law_test::{
    ExpectedOutcome, LawTestCoverage, LawTestPlan, LawTestPlanLaw, LawTestReport, LawTestScope,
    LawTestScopeError, LawTestViolation, WitnessBinding,
};
use neume_cat::laws::check_group_model;
use neume_cat::projection::{
    ProjectionAssignment, ProjectionCarrierScope, ProjectionLaw, ProjectionViolation,
};
use neume_cat::realization_lift::{LiftCheckLevel, LiftLaw, LiftViolation};
use neume_cat::realization_preservation::{
    PreservationAssignment, PreservationLaw, PreservationScope, PreservationViolation,
    RealizationCapability,
};
use neume_cat::registration::{
    CarrierStrategy, CategoricalModelRegistration, CheckTarget, CodecValidationInput, LiftClaim,
    ModelClaims, ModelDeclaration, OperationArity, OperationDeclaration, ProjectionClaim,
    RegistrationValueCodec, ScopedCheckerResult, StableKey, ValueCodecDeclaration, ValueCodecError,
    certify_model,
};

fn key(value: &str) -> StableKey {
    StableKey::new(value).unwrap()
}

fn complete_category_report() -> LawTestReport {
    let objects = IndiscreteObj::<2>::carrier();
    let morphisms = IndiscreteMor::<2>::carrier();
    let category = neume_cat::UnderlyingCategory(IndiscreteGroupoid);
    let mut plan = LawTestPlan::new();
    plan.check_category(
        key("category"),
        LawTestScope::complete_finite(key("scope.category"), 6, 64).unwrap(),
        ExpectedOutcome::Pass,
        &category,
        &objects,
        &morphisms,
    )
    .unwrap();
    let group = Zn::<2>::carrier();
    plan.check_algebraic_fallible(
        key("group"),
        LawTestScope::complete_finite(key("scope.group"), group.len(), 32).unwrap(),
        ExpectedOutcome::Pass,
        || check_group_model("external-z2", &group),
    )
    .unwrap();
    plan.finish().unwrap()
}

struct ExternalCodec;

impl RegistrationValueCodec for ExternalCodec {
    type Value = u8;
    type Wire = [u8; 2];

    fn key(&self) -> StableKey {
        key("codec.external.harness-v1")
    }

    fn encode(&self, value: &Self::Value) -> Self::Wire {
        [0x71, *value]
    }

    fn decode(&self, wire: &Self::Wire) -> Result<Self::Value, ValueCodecError> {
        if wire[0] != 0x71 || wire[1] > 1 {
            return Err(ValueCodecError::new(
                key("codec.external.invalid"),
                "expected tagged Z2 value",
            ));
        }
        Ok(wire[1])
    }
}

/// An external package model built wholly from the public harness contract.
struct ExternalHarnessModel {
    report: LawTestReport,
    declaration: ModelDeclaration,
    codec: ExternalCodec,
}

impl ExternalHarnessModel {
    fn new() -> Self {
        let report = complete_category_report();
        let declaration = ModelDeclaration::new(
            key("theory.external.harness"),
            key("model.external.harness"),
            CarrierStrategy::CompleteFinite { values: 6 },
            ValueCodecDeclaration::new(
                key("codec.external.harness-v1"),
                neume_cat::registration::CheckerScope::new(
                    key("scope.codec"),
                    CarrierStrategy::CompleteFinite { values: 2 },
                    4,
                ),
            ),
        )
        .with_operations(vec![
            OperationDeclaration::new(key("category.id"), OperationArity::Fixed(1)),
            OperationDeclaration::new(key("category.compose"), OperationArity::Fixed(2)),
            OperationDeclaration::new(key("group.op"), OperationArity::Fixed(2)),
        ])
        .with_claims(ModelClaims {
            algebraic: vec![key("category"), key("group")],
            projection: ProjectionClaim::Unsupported,
            lift: LiftClaim::Unsupported,
            preservation: Vec::new(),
        })
        .with_required_checks(report.requirements());
        Self {
            report,
            declaration,
            codec: ExternalCodec,
        }
    }
}

impl CategoricalModelRegistration for ExternalHarnessModel {
    type Codec = ExternalCodec;

    fn declaration(&self) -> ModelDeclaration {
        self.declaration.clone()
    }

    fn value_codec(&self) -> &Self::Codec {
        &self.codec
    }

    fn codec_validation_input(&self) -> CodecValidationInput<u8, [u8; 2]> {
        CodecValidationInput::new([0, 1], [[0, 0], [0x71, 2]])
    }

    fn run_control_checks(&self) -> Vec<ScopedCheckerResult> {
        self.report.results()
    }
}

#[test]
fn external_model_builds_registration_plan_and_results_without_manual_conversion() {
    let model = ExternalHarnessModel::new();
    assert_eq!(model.report.entries().len(), 2);
    assert_eq!(
        model.report.coverage(),
        LawTestCoverage::ExhaustiveCompleteFinite
    );
    let certified = certify_model(model).unwrap();
    assert_eq!(certified.results().len(), 2);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BrokenArrow {
    Identity,
    A,
    B,
}

#[derive(Debug)]
struct BrokenCategory;

impl Category for BrokenCategory {
    type Obj = ();
    type Mor = BrokenArrow;

    fn src(&self, _morphism: &Self::Mor) -> Self::Obj {}

    fn tgt(&self, _morphism: &Self::Mor) -> Self::Obj {}

    fn id(&self, _object: &Self::Obj) -> Self::Mor {
        BrokenArrow::Identity
    }

    fn compose(&self, first: &Self::Mor, second: &Self::Mor) -> Option<Self::Mor> {
        Some(match (*first, *second) {
            (BrokenArrow::Identity, value) | (value, BrokenArrow::Identity) => value,
            (BrokenArrow::A, _) => BrokenArrow::B,
            (BrokenArrow::B, _) => BrokenArrow::A,
        })
    }
}

fn broken_category_plan(expected: ExpectedOutcome) -> Result<LawTestReport, LawTestPlanLaw> {
    let mut plan = LawTestPlan::new();
    plan.check_category(
        key("category"),
        LawTestScope::complete_finite(key("scope.broken-category"), 4, 64).unwrap(),
        expected,
        &BrokenCategory,
        &[()],
        &[BrokenArrow::Identity, BrokenArrow::A, BrokenArrow::B],
    )
    .map_err(|failure| failure.law)?;
    plan.finish().map_err(|failure| failure.law)
}

#[test]
fn deliberate_negative_retains_exact_law_and_witness() {
    let report = broken_category_plan(ExpectedOutcome::Violation).unwrap();
    let associativity = report.entries()[0]
        .violations
        .iter()
        .find(|violation| violation.law.as_str() == "associativity")
        .expect("named associativity witness");
    assert_eq!(associativity.witness[0].name, "carrier_indices");
    assert!(
        associativity.witness[0].value.starts_with('['),
        "{associativity:#?}"
    );
    let neume_cat::registration::CheckerOutcome::Failed(failures) =
        &report.entries()[0].result.outcome
    else {
        panic!("negative result must stay failed");
    };
    assert!(
        failures
            .iter()
            .any(|failure| failure.law.as_str() == "associativity")
    );
}

#[test]
fn positive_and_negative_expectations_cannot_silently_invert() {
    assert_eq!(
        broken_category_plan(ExpectedOutcome::Pass).unwrap_err(),
        LawTestPlanLaw::UnexpectedViolation
    );

    let mut plan = LawTestPlan::new();
    let failure = plan
        .check_algebraic(
            key("group"),
            LawTestScope::complete_finite(key("scope.false-negative"), 2, 1).unwrap(),
            ExpectedOutcome::Violation,
            Vec::<Infallible>::new,
        )
        .unwrap_err();
    assert_eq!(failure.law, LawTestPlanLaw::MissingExpectedViolation);
}

#[test]
fn bounded_sampled_and_infinite_scopes_are_unmistakably_non_exhaustive() {
    let bounded = LawTestScope::bounded(key("scope.bounded"), "depth at most four", 4, 16).unwrap();
    let sampled = LawTestScope::deterministic_sampled(
        key("scope.sampled"),
        "seeded package fixture",
        8,
        0x5eed,
        64,
    )
    .unwrap();
    let infinite =
        LawTestScope::infinite(key("scope.infinite"), "all integer translations", 32).unwrap();
    assert_eq!(sampled.deterministic_seed(), Some(0x5eed));
    let CarrierStrategy::Sampled { description, .. } = sampled.carrier() else {
        panic!("sampled scope changed carrier kind");
    };
    assert!(description.contains("deterministic_seed=24301"));

    let mut plan = LawTestPlan::new();
    for (law, scope) in [
        ("bounded-law", bounded),
        ("sampled-law", sampled),
        ("infinite-law", infinite),
    ] {
        plan.check_algebraic(
            key(law),
            scope,
            ExpectedOutcome::Pass,
            Vec::<Infallible>::new,
        )
        .unwrap();
    }
    let report = plan.finish().unwrap();
    assert_eq!(report.coverage(), LawTestCoverage::NonExhaustive);
    assert!(report.entries().iter().all(|entry| {
        entry.scope.coverage() == LawTestCoverage::NonExhaustive
            && !entry.requirement.scope.carrier.is_exhaustive()
    }));
}

#[test]
fn empty_and_vacuous_scopes_and_plans_fail_stably() {
    assert_eq!(
        LawTestScope::complete_finite(key("scope.empty"), 0, 1).unwrap_err(),
        LawTestScopeError::EmptyCarrier
    );
    assert_eq!(
        LawTestScope::complete_finite(key("scope.zero"), 1, 0).unwrap_err(),
        LawTestScopeError::ZeroAssignments
    );
    assert_eq!(
        LawTestScope::infinite(key("scope.blank"), " ", 1).unwrap_err(),
        LawTestScopeError::EmptyDescription
    );
    assert_eq!(
        LawTestPlan::new().finish().unwrap_err().law,
        LawTestPlanLaw::EmptyPlan
    );
}

#[test]
fn projection_lift_and_preservation_adapters_retain_structured_witnesses() {
    let category_scope = ProjectionCarrierScope {
        abstract_name: "abstract".to_owned(),
        abstract_objects: 2,
        abstract_morphisms: 4,
        concrete_name: "concrete".to_owned(),
        concrete_objects: 4,
        concrete_morphisms: 16,
    };
    let assignment = ProjectionAssignment {
        abstract_objects: vec![1],
        abstract_morphisms: vec![2],
        concrete_objects: vec![3],
        concrete_morphisms: vec![4, 5],
    };
    let projection = ProjectionViolation {
        law: ProjectionLaw::PreserveComposition,
        scope: category_scope.clone(),
        assignment: assignment.clone(),
        detail: "projection composite differs".to_owned(),
    };
    assert_eq!(projection.law_name(), "preserve_composition");
    assert_eq!(
        projection.witness(),
        vec![
            WitnessBinding::new("abstract_objects", "[1]"),
            WitnessBinding::new("abstract_morphisms", "[2]"),
            WitnessBinding::new("concrete_objects", "[3]"),
            WitnessBinding::new("concrete_morphisms", "[4, 5]"),
        ]
    );

    let lift = LiftViolation {
        level: LiftCheckLevel::Cocartesian,
        law: LiftLaw::FactorizationUniqueness,
        scope: category_scope.clone(),
        assignment: assignment.clone(),
        detail: "two mediators".to_owned(),
    };
    assert_eq!(lift.law_name(), "factorization_uniqueness");
    assert_eq!(
        lift.witness()[0],
        WitnessBinding::new("level", "Cocartesian")
    );

    let preservation = PreservationViolation {
        capability: RealizationCapability::Parallel,
        law: PreservationLaw::ParallelIndependence,
        scope: PreservationScope {
            categories: category_scope,
            semantic_name: "temporal".to_owned(),
            semantic_values: 3,
            tick_name: None,
            ticks: 0,
        },
        assignment: PreservationAssignment {
            categories: assignment,
            semantic_values: vec![1, 2],
            ticks: Vec::new(),
        },
        detail: "parallel order differs".to_owned(),
    };
    let mut plan = LawTestPlan::new();
    plan.check_preservation(
        RealizationCapability::Parallel,
        LawTestScope::complete_finite(key("scope.parallel"), 3, 9).unwrap(),
        ExpectedOutcome::Violation,
        || vec![preservation],
    )
    .unwrap();
    let report = plan.finish().unwrap();
    let violation = &report.entries()[0].violations[0];
    assert_eq!(violation.law.as_str(), "parallel_independence");
    assert!(
        violation
            .witness
            .contains(&WitnessBinding::new("semantic_values", "[1, 2]"))
    );
}

#[derive(Debug)]
struct ExternalViolation {
    law: &'static str,
    index: usize,
}

impl LawTestViolation for ExternalViolation {
    fn law_name(&self) -> &str {
        self.law
    }

    fn witness(&self) -> Vec<WitnessBinding> {
        vec![WitnessBinding::new(
            "external_index",
            self.index.to_string(),
        )]
    }

    fn assignment_indices(&self) -> Vec<usize> {
        vec![self.index]
    }

    fn detail(&self) -> String {
        "external checker witness".to_owned()
    }
}

#[test]
fn external_checker_extends_harness_without_a_central_match_arm() {
    let mut plan = LawTestPlan::new();
    plan.check_algebraic(
        key("external-law-family"),
        LawTestScope::bounded(key("scope.external"), "external carrier", 3, 3).unwrap(),
        ExpectedOutcome::Violation,
        || {
            vec![ExternalViolation {
                law: "external_failure",
                index: 2,
            }]
        },
    )
    .unwrap();
    let report = plan.finish().unwrap();
    let violation = &report.entries()[0].violations[0];
    assert_eq!(violation.law.as_str(), "external_failure");
    assert_eq!(
        violation.witness,
        vec![WitnessBinding::new("external_index", "2")]
    );
    assert_eq!(
        report.entries()[0].requirement.target,
        CheckTarget::Algebraic(key("external-law-family"))
    );
}
