#![allow(missing_docs)]

use neume_cat::registration::{
    CapabilityDeclaration, CarrierStrategy, CategoricalModelRegistration, CheckerScope,
    CodecValidationInput, ModelDeclaration, RegistrationValueCodec, StableKey,
    ValueCodecDeclaration, ValueCodecError, certify_model,
};
use neume_package::{
    ComponentContract, ComponentKind, FailedModelEvidence, ModelEvidenceFingerprint,
    PackageContract, PackageDefinition, PackageId, PackageRegistry, PackageRegistryError,
    PackageVersion, RegistryId, ready_model_requirement,
};

fn key(value: &str) -> StableKey {
    StableKey::new(value).expect("test key is valid")
}

#[derive(Clone)]
struct TinyCodec {
    key: StableKey,
}

impl RegistrationValueCodec for TinyCodec {
    type Value = u8;
    type Wire = i16;

    fn key(&self) -> StableKey {
        self.key.clone()
    }

    fn encode(&self, value: &Self::Value) -> Self::Wire {
        i16::from(*value)
    }

    fn decode(&self, wire: &Self::Wire) -> Result<Self::Value, ValueCodecError> {
        match *wire {
            0 => Ok(0),
            1 => Ok(1),
            _ => Err(ValueCodecError::new(
                key("test.codec.out_of_range"),
                "wire is outside the finite carrier",
            )),
        }
    }
}

struct TinyModel {
    codec: TinyCodec,
    declared_codec: StableKey,
}

impl TinyModel {
    fn valid() -> Self {
        Self {
            codec: TinyCodec {
                key: key("test.tiny.codec.v1"),
            },
            declared_codec: key("test.tiny.codec.v1"),
        }
    }

    fn bad_codec_key() -> Self {
        Self {
            codec: TinyCodec {
                key: key("test.tiny.codec.actual"),
            },
            declared_codec: key("test.tiny.codec.claimed"),
        }
    }
}

impl CategoricalModelRegistration for TinyModel {
    type Codec = TinyCodec;

    fn declaration(&self) -> ModelDeclaration {
        ModelDeclaration::new(
            key("test.tiny.theory"),
            key("test.tiny.model"),
            CarrierStrategy::CompleteFinite { values: 2 },
            ValueCodecDeclaration::new(
                self.declared_codec.clone(),
                CheckerScope::new(
                    key("test.tiny.codec.scope"),
                    CarrierStrategy::CompleteFinite { values: 2 },
                    3,
                ),
            ),
        )
        .with_capabilities(vec![CapabilityDeclaration::supported(key(
            "test.tiny.capability",
        ))])
    }

    fn value_codec(&self) -> &Self::Codec {
        &self.codec
    }

    fn codec_validation_input(&self) -> CodecValidationInput<u8, i16> {
        CodecValidationInput::new(vec![0, 1], vec![9])
    }

    fn run_control_checks(&self) -> Vec<neume_cat::registration::ScopedCheckerResult> {
        Vec::new()
    }
}

fn contract() -> PackageContract {
    PackageContract::new(
        PackageId::new("org.example.evidence").expect("valid package id"),
        PackageVersion::new(1, 0, 0),
        "Evidence behavior test package.",
    )
}

fn registry() -> PackageRegistry {
    PackageRegistry::new(RegistryId::new("test.evidence.registry").expect("valid registry id"))
}

#[test]
fn sealed_ready_evidence_registers_and_projects_capabilities() {
    let ready = certify_model(TinyModel::valid()).expect("model certifies");
    let requirement = ready_model_requirement(&ready);
    let mut contract = contract();
    contract.model_evidence.push(requirement);

    let projection = registry()
        .register(PackageDefinition::new(contract).with_ready_model(ready))
        .expect("ready package registers")
        .projection();
    assert_eq!(
        projection.packages[0].models[0].capabilities,
        ["test.tiny.capability"]
    );
}

#[test]
fn absent_evidence_rejects_registration_atomically() {
    let ready = certify_model(TinyModel::valid()).expect("model certifies");
    let mut contract = contract();
    contract
        .model_evidence
        .push(ready_model_requirement(&ready));
    let mut registry = registry();

    let error = registry
        .register(PackageDefinition::new(contract))
        .expect_err("missing certificate rejects");
    assert!(matches!(
        error,
        PackageRegistryError::MissingModelEvidence { .. }
    ));
    assert_eq!(registry.snapshot().revision(), 0);
}

#[test]
fn stale_evidence_rejects_registration_atomically() {
    let ready = certify_model(TinyModel::valid()).expect("model certifies");
    let mut requirement = ready_model_requirement(&ready);
    requirement.fingerprint = ModelEvidenceFingerprint(requirement.fingerprint.0 ^ 1);
    let mut contract = contract();
    contract.model_evidence.push(requirement);
    let mut registry = registry();

    let error = registry
        .register(PackageDefinition::new(contract).with_ready_model(ready))
        .expect_err("stale certificate rejects");
    assert!(matches!(
        error,
        PackageRegistryError::StaleModelEvidence { .. }
    ));
    assert_eq!(registry.snapshot().revision(), 0);
}

#[test]
fn failed_control_evidence_is_never_registry_ready() {
    let Err(failure) = certify_model(TinyModel::bad_codec_key()) else {
        panic!("bad model must fail");
    };
    let diagnostics = failure
        .diagnostics()
        .iter()
        .map(ToString::to_string)
        .collect();
    let failed = FailedModelEvidence {
        theory: key("test.tiny.theory"),
        model: key("test.tiny.model"),
        diagnostics,
    };

    let error = registry()
        .register(PackageDefinition::new(contract()).with_failed_model(failed))
        .expect_err("failed evidence rejects");
    assert!(matches!(
        error,
        PackageRegistryError::FailedModelEvidence { .. }
    ));
}

#[test]
fn unavailable_component_capability_rejects_before_publication() {
    let mut contract = contract();
    contract.analyses.push(
        ComponentContract::new(
            key("test.analysis"),
            ComponentKind::Analysis,
            "Requires an unavailable capability.",
            "Fixture values with the declared analysis capability.",
            "Register a certified model that provides the required capability.",
        )
        .requiring(vec![key("test.capability.missing")]),
    );
    let error = registry()
        .register(PackageDefinition::new(contract))
        .expect_err("missing capability rejects");
    assert!(matches!(
        error,
        PackageRegistryError::MissingCapability { .. }
    ));
}

#[test]
fn component_guidance_is_required_before_publication() {
    for (applicability, remediation, expected_field) in [
        ("", "repair the fixture value", "component applicability"),
        (
            "fixture values in the declared carrier",
            " ",
            "component remediation",
        ),
    ] {
        let mut contract = contract();
        contract.analyses.push(ComponentContract::new(
            key("test.guided.analysis"),
            ComponentKind::Analysis,
            "Analyze a guided fixture value.",
            applicability,
            remediation,
        ));
        let error = registry()
            .register(PackageDefinition::new(contract))
            .expect_err("blank guidance rejects");
        assert_eq!(
            error,
            PackageRegistryError::EmptyText {
                field: expected_field
            }
        );
    }
}

#[test]
fn package_identity_is_never_implicitly_replaced() {
    let mut registry = registry();
    registry
        .register(PackageDefinition::new(contract()))
        .expect("first package registers");
    let mut replacement = contract();
    replacement.version = PackageVersion::new(2, 0, 0);
    let error = registry
        .register(PackageDefinition::new(replacement))
        .expect_err("replacement must be explicit outside registry composition");
    assert!(matches!(
        error,
        PackageRegistryError::PackageConflict { .. }
    ));
    assert_eq!(registry.snapshot().revision(), 1);
}
