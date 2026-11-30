//! Public registration contract exercised by a test-defined external model.

use neume_cat::realization_lift::LiftCheckLevel;
use neume_cat::realization_preservation::RealizationCapability;
use neume_cat::registration::{
    CapabilityDeclaration, CarrierStrategy, CategoricalModelRegistration, CertificationCoverage,
    CertificationLaw, CertificationReadiness, CheckRequirement, CheckTarget, CheckerFailure,
    CheckerScope, CodecValidationInput, DeclaredAvailability, LiftClaim, ModelClaims,
    ModelDeclaration, OperationArity, OperationDeclaration, ProjectionClaim,
    RegistrationValueCodec, RegistryReadyModel, ScopedCheckerResult, StableKey,
    ValueCodecDeclaration, ValueCodecError, certify_model, realization_capability_key,
};

fn key(value: &str) -> StableKey {
    StableKey::new(value).unwrap()
}

fn complete_scope(name: &str, assignments: usize) -> CheckerScope {
    CheckerScope::new(
        key(name),
        CarrierStrategy::CompleteFinite { values: 2 },
        assignments,
    )
}

fn sampled_scope(name: &str, assignments: usize) -> CheckerScope {
    CheckerScope::new(
        key(name),
        CarrierStrategy::Sampled {
            description: "fixed deterministic regression sample".to_owned(),
            samples: 2,
        },
        assignments,
    )
}

fn declaration_with(
    carrier: CarrierStrategy,
    scope: impl Fn(&str, usize) -> CheckerScope,
) -> ModelDeclaration {
    let category = key("category");
    let sequential = realization_capability_key(RealizationCapability::Sequential);
    let signal = realization_capability_key(RealizationCapability::Signal);
    let claims = ModelClaims {
        algebraic: vec![category.clone()],
        projection: ProjectionClaim::Functor,
        lift: LiftClaim::Chosen,
        preservation: vec![sequential.clone()],
    };
    let codec = ValueCodecDeclaration::new(key("codec.external.u8-v1"), scope("scope.codec", 4));
    ModelDeclaration::new(
        key("theory.external.category"),
        key("model.external.z2"),
        carrier,
        codec,
    )
    .with_operations(vec![
        OperationDeclaration::new(key("category.id"), OperationArity::Fixed(1)),
        OperationDeclaration::new(key("category.compose"), OperationArity::Fixed(2)),
    ])
    .with_capabilities(vec![
        CapabilityDeclaration::supported(sequential.clone()),
        CapabilityDeclaration::unsupported(signal, "this model has no pointwise signal carrier"),
    ])
    .with_claims(claims)
    .with_required_checks(vec![
        CheckRequirement::new(CheckTarget::Algebraic(category), scope("scope.category", 8)),
        CheckRequirement::new(
            CheckTarget::ProjectionFunctor,
            scope("scope.projection", 16),
        ),
        CheckRequirement::new(
            CheckTarget::Lift(LiftCheckLevel::Chosen),
            scope("scope.lift", 8),
        ),
        CheckRequirement::new(
            CheckTarget::Preservation(sequential),
            scope("scope.sequential", 4),
        ),
    ])
}

/// This type lives entirely in the integration test. No crate-owned model
/// enum, factory, or match arm knows that it exists.
struct ExternalRegistration {
    declaration: ModelDeclaration,
    results: Vec<ScopedCheckerResult>,
    codec: ExternalCodec,
    include_rejected_wires: bool,
}

impl ExternalRegistration {
    fn passing(declaration: ModelDeclaration) -> Self {
        let results = declaration
            .required_checks
            .iter()
            .map(|requirement| {
                ScopedCheckerResult::passed(requirement.target.clone(), requirement.scope.clone())
            })
            .collect();
        Self {
            declaration,
            results,
            codec: ExternalCodec {
                accept_empty: false,
            },
            include_rejected_wires: true,
        }
    }
}

struct ExternalCodec {
    accept_empty: bool,
}

impl RegistrationValueCodec for ExternalCodec {
    type Value = u8;
    type Wire = Vec<u8>;

    fn key(&self) -> StableKey {
        key("codec.external.u8-v1")
    }

    fn encode(&self, value: &Self::Value) -> Self::Wire {
        vec![0xa5, *value]
    }

    fn decode(&self, wire: &Self::Wire) -> Result<Self::Value, ValueCodecError> {
        if self.accept_empty && wire.is_empty() {
            return Ok(0);
        }
        let [0xa5, value] = wire.as_slice() else {
            return Err(ValueCodecError::new(
                key("codec.invalid_shape"),
                "expected tag and one value byte",
            ));
        };
        if *value > 1 {
            return Err(ValueCodecError::new(
                key("codec.out_of_carrier"),
                "value is outside Z2",
            ));
        }
        Ok(*value)
    }
}

impl CategoricalModelRegistration for ExternalRegistration {
    type Codec = ExternalCodec;

    fn declaration(&self) -> ModelDeclaration {
        self.declaration.clone()
    }

    fn value_codec(&self) -> &Self::Codec {
        &self.codec
    }

    fn codec_validation_input(
        &self,
    ) -> CodecValidationInput<
        <Self::Codec as RegistrationValueCodec>::Value,
        <Self::Codec as RegistrationValueCodec>::Wire,
    > {
        let rejected_wires = if self.include_rejected_wires {
            vec![Vec::new(), vec![0xff, 0]]
        } else {
            Vec::new()
        };
        CodecValidationInput::new([0, 1], rejected_wires)
    }

    fn run_control_checks(&self) -> Vec<ScopedCheckerResult> {
        self.results.clone()
    }
}

fn later_registry_boundary(model: &impl RegistryReadyModel) -> CertificationReadiness {
    assert!(!model.certified_declaration().required_checks.is_empty());
    assert!(model.certified_results().iter().all(|result| matches!(
        result.outcome,
        neume_cat::registration::CheckerOutcome::Passed
    )));
    assert_eq!(model.certified_codec().round_trip_values, 2);
    assert_eq!(model.certified_codec().rejected_wires, 2);
    model.certification_readiness()
}

#[test]
fn valid_complete_finite_external_model_certifies_for_registry_use() {
    let declaration = declaration_with(
        CarrierStrategy::CompleteFinite { values: 2 },
        complete_scope,
    );
    let certified = certify_model(ExternalRegistration::passing(declaration)).unwrap();

    assert_eq!(
        certified.coverage(),
        CertificationCoverage::ExhaustiveCompleteFinite
    );
    assert_eq!(
        later_registry_boundary(&certified),
        CertificationReadiness::ControlCertifiedExhaustive
    );
    assert_eq!(
        certified.declaration().theory_key.as_str(),
        "theory.external.category"
    );
    assert_eq!(
        certified.declaration().model_key.as_str(),
        "model.external.z2"
    );
}

#[test]
fn failed_scoped_checker_prevents_certification() {
    let declaration = declaration_with(
        CarrierStrategy::CompleteFinite { values: 2 },
        complete_scope,
    );
    let mut registration = ExternalRegistration::passing(declaration);
    let failed_requirement = registration.declaration.required_checks[1].clone();
    registration.results[1] = ScopedCheckerResult::failed(
        failed_requirement.target,
        failed_requirement.scope,
        vec![CheckerFailure::new(
            key("projection.preserve_composition"),
            vec![0, 1],
            "projected composite differs",
        )],
    );

    let failure = certify_model(registration).err().expect("must not certify");
    assert!(failure.diagnostics().iter().any(|diagnostic| {
        diagnostic.law == CertificationLaw::CheckerFailed
            && diagnostic
                .key
                .as_ref()
                .is_some_and(|key| key.as_str() == "projection.preserve_composition")
    }));
}

#[test]
fn permissive_codec_cannot_cross_the_certification_boundary() {
    let declaration = declaration_with(
        CarrierStrategy::CompleteFinite { values: 2 },
        complete_scope,
    );
    let mut registration = ExternalRegistration::passing(declaration);
    registration.codec.accept_empty = true;

    let failure = certify_model(registration).err().expect("must not certify");
    assert!(failure.diagnostics().iter().any(|diagnostic| {
        diagnostic.law == CertificationLaw::CodecAcceptedMalformed
            && diagnostic
                .scope
                .as_ref()
                .is_some_and(|scope| scope.as_str() == "scope.codec")
    }));
}

#[test]
fn codec_without_malformed_wire_fixtures_cannot_certify() {
    let declaration = declaration_with(
        CarrierStrategy::CompleteFinite { values: 2 },
        complete_scope,
    );
    let mut registration = ExternalRegistration::passing(declaration);
    registration.include_rejected_wires = false;

    let failure = certify_model(registration).err().expect("must not certify");
    assert!(failure.diagnostics().iter().any(|diagnostic| {
        diagnostic.law == CertificationLaw::EmptyCodecRejection
            && diagnostic.law.name() == "empty_codec_rejection"
    }));
}

#[test]
fn sampled_model_certifies_but_is_unmistakably_non_exhaustive() {
    let declaration = declaration_with(
        CarrierStrategy::Sampled {
            description: "two representative values".to_owned(),
            samples: 2,
        },
        sampled_scope,
    );
    let certified = certify_model(ExternalRegistration::passing(declaration)).unwrap();

    assert_eq!(certified.coverage(), CertificationCoverage::NonExhaustive);
    assert_eq!(
        certified.readiness(),
        CertificationReadiness::ControlCertifiedNonExhaustive
    );
    assert!(
        certified
            .declaration()
            .required_checks
            .iter()
            .all(|requirement| !requirement.scope.carrier.is_exhaustive())
    );
}

#[test]
fn unsupported_capability_remains_unsupported_after_certification() {
    let declaration = declaration_with(
        CarrierStrategy::CompleteFinite { values: 2 },
        complete_scope,
    );
    let certified = certify_model(ExternalRegistration::passing(declaration)).unwrap();
    let signal = certified
        .declaration()
        .capabilities
        .iter()
        .find(|capability| capability.key.as_str() == "realization.signal")
        .expect("signal declaration");

    assert!(matches!(
        &signal.availability,
        DeclaredAvailability::Unsupported { reason }
            if reason == "this model has no pointwise signal carrier"
    ));
    assert!(
        !certified
            .declaration()
            .claims
            .preservation
            .contains(&signal.key)
    );
}

#[test]
fn unsupported_capability_cannot_be_promoted_by_a_claim_or_passing_result() {
    let mut declaration = declaration_with(
        CarrierStrategy::CompleteFinite { values: 2 },
        complete_scope,
    );
    let signal = key("realization.signal");
    declaration.claims.preservation.push(signal.clone());
    let signal_requirement = CheckRequirement::new(
        CheckTarget::Preservation(signal),
        complete_scope("scope.signal", 4),
    );
    declaration.required_checks.push(signal_requirement);
    let registration = ExternalRegistration::passing(declaration);

    let failure = certify_model(registration).err().expect("must not certify");
    assert!(
        failure
            .diagnostics()
            .iter()
            .any(|diagnostic| { diagnostic.law == CertificationLaw::UnsupportedCapabilityClaimed })
    );
}

#[test]
fn missing_result_and_invalid_claim_dependencies_are_stable_failures() {
    let mut declaration = declaration_with(
        CarrierStrategy::CompleteFinite { values: 2 },
        complete_scope,
    );
    declaration.claims.projection = ProjectionClaim::Unsupported;
    let mut registration = ExternalRegistration::passing(declaration);
    registration.results.pop();

    let failure = certify_model(registration).err().expect("must not certify");
    let laws = failure
        .diagnostics()
        .iter()
        .map(|diagnostic| diagnostic.law)
        .collect::<Vec<_>>();
    assert!(laws.contains(&CertificationLaw::LiftRequiresProjection));
    assert!(laws.contains(&CertificationLaw::CheckWithoutClaim));
    assert!(laws.contains(&CertificationLaw::MissingCheckResult));
}
