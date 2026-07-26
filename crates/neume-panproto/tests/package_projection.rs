//! Package/registry projection conformance and olog traversal.

use neume_cat::registration::{
    CapabilityDeclaration, CarrierStrategy, CategoricalModelRegistration, CheckerScope,
    CodecValidationInput, ModelDeclaration, RegistrationValueCodec, ScopedCheckerResult,
    ValueCodecDeclaration, ValueCodecError, certify_model,
};
use neume_core::{IdentityDomain, SemanticId};
use neume_olog::Olog;
use neume_package::{
    ComponentContract, ComponentError, ComponentImplementation, ComponentKind, ComponentRequest,
    ModelDependency, ObjectSort, PackageContract, PackageDefinition, PackageDependency, PackageId,
    PackageRegistry, PackageValue, PackageVersion, RegistryId, StableKey, TheoryDependency,
    Vocabulary, ready_model_requirement,
};
use neume_panproto::{
    CoverageClass, PackageBridgeError, PackageProjectionCodec, STRUCTURAL_COVERAGE,
    decode_component_projection, decode_model_dependency_projection,
    decode_model_evidence_fingerprint, decode_model_projection, decode_package_projection,
    encode_component_projection, encode_model_dependency_projection,
    encode_model_evidence_fingerprint, encode_model_projection, encode_package_projection,
    package_schema, validate_package_schema,
};
use panproto_gat::ModelValue;

fn key(value: &str) -> StableKey {
    StableKey::new(value).expect("fixture key is valid")
}

#[derive(Clone)]
struct TinyCodec;

impl RegistrationValueCodec for TinyCodec {
    type Value = u8;
    type Wire = i16;

    fn key(&self) -> StableKey {
        key("fixture.package.codec.v1")
    }

    fn encode(&self, value: &Self::Value) -> Self::Wire {
        i16::from(*value)
    }

    fn decode(&self, wire: &Self::Wire) -> Result<Self::Value, ValueCodecError> {
        match *wire {
            0 => Ok(0),
            1 => Ok(1),
            _ => Err(ValueCodecError::new(
                key("fixture.package.codec.out_of_range"),
                "wire is outside the finite carrier",
            )),
        }
    }
}

struct TinyModel {
    codec: TinyCodec,
}

impl CategoricalModelRegistration for TinyModel {
    type Codec = TinyCodec;

    fn declaration(&self) -> ModelDeclaration {
        ModelDeclaration::new(
            key("fixture.package.theory"),
            key("fixture.package.model"),
            CarrierStrategy::CompleteFinite { values: 2 },
            ValueCodecDeclaration::new(
                key("fixture.package.codec.v1"),
                CheckerScope::new(
                    key("fixture.package.codec.scope"),
                    CarrierStrategy::CompleteFinite { values: 2 },
                    3,
                ),
            ),
        )
        .with_capabilities(vec![CapabilityDeclaration::supported(key(
            "fixture.package.capability",
        ))])
    }

    fn value_codec(&self) -> &Self::Codec {
        &self.codec
    }

    fn codec_validation_input(&self) -> CodecValidationInput<u8, i16> {
        CodecValidationInput::new(vec![0, 1], vec![9])
    }

    fn run_control_checks(&self) -> Vec<ScopedCheckerResult> {
        Vec::new()
    }
}

struct IdentityComponent {
    key: StableKey,
}

impl ComponentImplementation for IdentityComponent {
    fn key(&self) -> StableKey {
        self.key.clone()
    }

    fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
        Ok(request.input.clone())
    }
}

fn registry_projection() -> neume_package::RegistryProjection {
    let base_id = PackageId::new("org.example.package.base").expect("valid package id");
    let base_version = PackageVersion::new(1, 2, 3);
    let ready = certify_model(TinyModel { codec: TinyCodec }).expect("model certifies");
    let mut base = PackageContract::new(
        base_id.clone(),
        base_version,
        "Base package with a certified model.",
    );
    base.vocabulary = Vocabulary {
        object_sorts: vec![ObjectSort {
            key: key("fixture.package.sort"),
            description: "A projection-test object sort.".to_owned(),
        }],
    };
    base.constructors.push(
        ComponentContract::new(
            key("fixture.package.construct"),
            ComponentKind::Constructor,
            "Construct the fixture sort.",
        )
        .with_output_sort(key("fixture.package.sort")),
    );
    base.model_evidence.push(ready_model_requirement(&ready));

    let mut registry =
        PackageRegistry::new(RegistryId::new("fixture.package.registry").expect("valid id"));
    registry
        .register(
            PackageDefinition::new(base)
                .with_ready_model(ready)
                .with_component(IdentityComponent {
                    key: key("fixture.package.construct"),
                }),
        )
        .expect("base package registers");

    let dependency = PackageDependency {
        package: base_id,
        version: base_version,
    };
    let mut dependent = PackageContract::new(
        PackageId::new("org.example.package.dependent").expect("valid package id"),
        PackageVersion::new(2, 0, 0),
        "Dependent package exercising every package relationship.",
    );
    dependent.dependencies.push(dependency.clone());
    dependent.theory_dependencies.push(TheoryDependency {
        theory: key("fixture.package.theory"),
        provider: dependency.clone(),
    });
    dependent.model_dependencies.push(ModelDependency {
        theory: key("fixture.package.theory"),
        model: key("fixture.package.model"),
        provider: dependency,
        required_capabilities: vec![key("fixture.package.capability")],
    });
    dependent.typed_transforms.push(
        ComponentContract::new(
            key("fixture.package.transform"),
            ComponentKind::TypedTransform,
            "Identity transform over a dependency-provided sort.",
        )
        .with_input_sort(key("fixture.package.sort"))
        .with_output_sort(key("fixture.package.sort"))
        .requiring(vec![key("fixture.package.capability")]),
    );
    registry
        .register(
            PackageDefinition::new(dependent).with_component(IdentityComponent {
                key: key("fixture.package.transform"),
            }),
        )
        .expect("dependent package registers")
        .projection()
}

fn field_mut<'a>(value: &'a mut ModelValue, name: &str) -> &'a mut ModelValue {
    let ModelValue::Map(fields) = value else {
        panic!("expected record");
    };
    fields.get_mut(name).expect("field exists")
}

fn list_mut(value: &mut ModelValue) -> &mut Vec<ModelValue> {
    let ModelValue::List(values) = value else {
        panic!("expected list");
    };
    values
}

#[test]
fn every_public_projection_carrier_round_trips() {
    let schema = package_schema().expect("canonical schema builds");
    let projection = registry_projection();
    let codec = PackageProjectionCodec::new(&schema).expect("canonical schema validates");
    assert_eq!(
        codec.round_trip_registry(&projection).expect("round trip"),
        projection
    );

    let package = &projection.packages[1];
    let component = &package.components[0];
    let dependency = &package.model_dependencies[0];
    let model = &projection.packages[0].models[0];
    assert_eq!(
        decode_package_projection(&schema, &encode_package_projection(package))
            .expect("package round trip"),
        *package
    );
    assert_eq!(
        decode_component_projection(&schema, &encode_component_projection(component))
            .expect("component round trip"),
        *component
    );
    assert_eq!(
        decode_model_dependency_projection(
            &schema,
            &encode_model_dependency_projection(dependency)
        )
        .expect("model dependency round trip"),
        *dependency
    );
    assert_eq!(
        decode_model_projection(&schema, &encode_model_projection(model))
            .expect("model round trip"),
        *model
    );
    assert_eq!(
        decode_model_evidence_fingerprint(
            &schema,
            &encode_model_evidence_fingerprint(model.evidence)
        )
        .expect("evidence round trip"),
        model.evidence
    );

    let required = [
        "ModelEvidenceFingerprint",
        "ComponentProjection",
        "ModelDependencyProjection",
        "ModelProjection",
        "PackageProjection",
        "RegistryProjection",
    ];
    for carrier in required {
        let coverage = STRUCTURAL_COVERAGE
            .iter()
            .find(|entry| entry.carrier == carrier)
            .expect("public package carrier has inventory coverage");
        assert_eq!(coverage.family, "package");
        assert_eq!(coverage.class, CoverageClass::RoundTripped);
    }
}

#[test]
fn malformed_stale_and_unknown_values_are_rejected() {
    let schema = package_schema().expect("schema builds");
    let projection = registry_projection();
    let codec = PackageProjectionCodec::new(&schema).expect("codec binds");

    let mut malformed = codec.encode_registry(&projection);
    let ModelValue::Map(fields) = &mut malformed else {
        panic!("registry is a record");
    };
    fields.insert("unexpected".to_owned(), ModelValue::Null);
    assert!(matches!(
        codec.decode_registry(&malformed),
        Err(PackageBridgeError::MalformedValue(_))
    ));

    let mut stale = codec.encode_registry(&projection);
    let packages = list_mut(field_mut(&mut stale, "packages"));
    let unrelated = SemanticId::from_canonical_slice(
        IdentityDomain::new("neume.test.stale-package-projection.v1"),
        b"unrelated",
    );
    *field_mut(&mut packages[0], "projection_id") = ModelValue::Str(unrelated.to_string());
    assert!(matches!(
        codec.decode_registry(&stale),
        Err(PackageBridgeError::StaleProjectionId { kind: "package" })
    ));

    let mut unknown = codec.encode_registry(&projection);
    let packages = list_mut(field_mut(&mut unknown, "packages"));
    let components = list_mut(field_mut(&mut packages[1], "components"));
    *field_mut(&mut components[0], "kind") = ModelValue::Str("future-central-match-arm".to_owned());
    assert!(matches!(
        codec.decode_registry(&unknown),
        Err(PackageBridgeError::UnknownComponent(kind))
            if kind == "future-central-match-arm"
    ));

    let mut stale_relationship = projection.clone();
    stale_relationship.packages[1].dependencies[0].1 = 99;
    let wire = codec.encode_registry(&stale_relationship);
    assert!(matches!(
        codec.decode_registry(&wire),
        Err(PackageBridgeError::InvalidRelationship(_))
    ));
}

#[test]
fn exact_schema_rejects_mutation_and_projects_to_traversable_olog() {
    let schema = package_schema().expect("schema builds");
    validate_package_schema(&schema).expect("canonical schema validates");

    let mut malformed = schema.clone();
    malformed.vertices.remove("package_projection.components");
    assert!(matches!(
        validate_package_schema(&malformed),
        Err(PackageBridgeError::MalformedSchema(_))
    ));

    // Olog::from_schema is intentionally only a generic presentation-graph
    // view. It adds no categorical laws, equations, or composition claims.
    assert!(schema.constraints.is_empty());
    assert!(schema.hyper_edges.is_empty());
    let olog = Olog::from_schema(schema);
    let rooted = olog
        .rooted_at("registry_projection")
        .expect("registry concept exists");
    for concept in [
        "registry_projection",
        "package_projection",
        "component_projection",
        "model_dependency_projection",
        "model_projection",
        "model_evidence_fingerprint",
    ] {
        assert!(
            rooted.contains_concept(concept),
            "`{concept}` is reachable from the registry projection"
        );
    }
    assert!(
        rooted
            .relations()
            .all(|(edge, _)| matches!(edge.kind.as_str(), "prop" | "type" | "item"))
    );
}
