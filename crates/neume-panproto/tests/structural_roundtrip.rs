//! Cross-family structural round-trip conformance tests.

use std::collections::BTreeSet;

use neume_core::{EIGHTH, SemanticId, SourceSpan, StrokeClass, TickRange};
use neume_panproto::*;
use neume_structure::*;
use panproto_gat::ModelValue;

fn record(fields: impl IntoIterator<Item = (String, ModelValue)>) -> ModelValue {
    ModelValue::Map(fields.into_iter().collect())
}

fn field_mut<'a>(value: &'a mut ModelValue, name: &str) -> &'a mut ModelValue {
    let ModelValue::Map(fields) = value else {
        panic!("expected record");
    };
    fields.get_mut(name).unwrap()
}

fn list_mut(value: &mut ModelValue) -> &mut Vec<ModelValue> {
    let ModelValue::List(values) = value else {
        panic!("expected list");
    };
    values
}

fn key(value: &str) -> ExtensionKey {
    ExtensionKey::new(value).unwrap()
}

fn payload(fields: impl IntoIterator<Item = (&'static str, ExtensionValue)>) -> ExtensionPayload {
    ExtensionPayload::from_fields(
        fields
            .into_iter()
            .map(|(name, value)| ExtensionField::new(key(name), value)),
    )
    .unwrap()
}

struct Subject {
    context: MusicalContext,
    diagram: MusicalDiagram,
    region: MusicalRegion,
    left: Entity,
    relation: Relation,
}

fn subject() -> Subject {
    let theory = TheoryRef::new("conformance-theory", "1").unwrap();
    let requirements = ModelContextRequirements::new()
        .with_tuning(FieldRequirement::Required)
        .with_temporal_modes([TemporalMode::Cycle])
        .require_capability(CapabilityName::new("polyphonic").unwrap())
        .unwrap();
    let model = ModelRef::new(&theory, "conformance-model", "1", requirements).unwrap();
    let tuning = TuningReference::Ratios(
        RatioTuning::new(
            [
                TuningRatio::new(1, 1).unwrap(),
                TuningRatio::new(3, 2).unwrap(),
            ],
            Some(TuningRatio::new(2, 1).unwrap()),
        )
        .unwrap(),
    );
    let temporal = TemporalContext::Cycle(CycleContext::new([3, 2, 2], 0).unwrap());
    let ensemble = EnsembleCapabilities::new()
        .with_capability(CapabilityName::new("polyphonic").unwrap())
        .with_max_simultaneous_entities(8)
        .unwrap();
    let context = MusicalContext::builder(
        theory,
        model,
        temporal,
        DeterministicSeedPath::root(u64::MAX)
            .child_name("roundtrip")
            .unwrap()
            .child_iteration(7),
    )
    .with_tuning(tuning)
    .with_ensemble(ensemble)
    .with_selected_package(PackageRef::new("conformance-package", "1.0.0").unwrap())
    .build()
    .unwrap();

    let left = Entity::new(
        &context,
        EntityKey::new("left").unwrap(),
        EntityKind::new("aggregate").unwrap(),
        payload([
            ("enabled", ExtensionValue::Boolean(true)),
            (
                "nested",
                ExtensionValue::Record(payload([(
                    "ratios",
                    ExtensionValue::Sequence(vec![
                        ExtensionValue::Ratio(TuningRatio::new(5, 4).unwrap()),
                        ExtensionValue::Text(ExtensionText::new("third").unwrap()),
                    ]),
                )])),
            ),
        ]),
    );
    let right = Entity::new(
        &context,
        EntityKey::new("right").unwrap(),
        EntityKind::new("role").unwrap(),
        payload([("function", ExtensionValue::Symbol(key("answer")))]),
    );
    let relation = Relation::new(
        &context,
        RelationKey::new("link").unwrap(),
        RelationKind::new("association").unwrap(),
        vec![
            RelationEndpoint::new(key("from"), left.id()),
            RelationEndpoint::new(key("to"), right.id()),
        ],
        ExtensionPayload::new(),
    )
    .unwrap();
    let mut builder = MusicalDiagram::builder(&context);
    builder.add_entity(right.clone()).unwrap();
    builder.add_entity(left.clone()).unwrap();
    builder.add_relation(relation.clone()).unwrap();
    let diagram = builder.build().unwrap();
    let region = MusicalRegion::new(
        &diagram,
        RegionSupport::Interval(FiniteInterval::new(0, 1_920).unwrap()),
        [right.id(), left.id()],
        [relation.id()],
    )
    .unwrap();
    Subject {
        context,
        diagram,
        region,
        left,
        relation,
    }
}

fn provenance() -> AnalysisProvenance {
    AnalysisProvenance::new(
        AnalysisMethod::new("conformance-method").unwrap(),
        PackageRef::new("conformance-package", "1.0.0").unwrap(),
        [
            ProvenanceSource::whole(SourceReference::new("corpus").unwrap()),
            ProvenanceSource::with_span(
                SourceReference::new("score").unwrap(),
                SourceSpan::new(10, 30).unwrap(),
            )
            .unwrap(),
        ],
        payload([("passes", ExtensionValue::Count(2))]),
    )
    .unwrap()
}

fn analysis(subject: &Subject, kind: &str, status: AnalysisStatus) -> Analysis {
    Analysis::new(
        &subject.context,
        &subject.region,
        AnalysisSpec::new(
            AnalysisFrameRef::new("open-frame", "1").unwrap(),
            AnalysisKind::new(kind).unwrap(),
            payload([("label", ExtensionValue::Symbol(key(kind)))]),
            provenance(),
            AnalysisAuthority::Inferred,
            status,
        )
        .with_confidence(Confidence::new(3, 4).unwrap()),
    )
    .unwrap()
}

#[test]
fn coverage_inventory_is_unique_explicit_and_machine_readable() {
    let inventory = structural_coverage_inventory();
    assert_eq!(inventory, STRUCTURAL_COVERAGE);
    assert!(inventory.iter().all(|entry| !entry.carrier.is_empty()));
    assert!(inventory.iter().all(|entry| matches!(
        entry.class,
        CoverageClass::RoundTripped
            | CoverageClass::IntentionallyLeafOnly
            | CoverageClass::NotYetBridged
    )));
    assert!(
        inventory
            .iter()
            .all(|entry| entry.class != CoverageClass::NotYetBridged),
        "a public structural carrier is still outside the canonical harness"
    );
    let families = inventory
        .iter()
        .map(|entry| entry.family)
        .collect::<BTreeSet<_>>();
    assert_eq!(
        families,
        BTreeSet::from([
            "analysis",
            "context",
            "diagram",
            "identity",
            "package",
            "realize",
            "region",
            "transform",
        ])
    );
    let names = inventory
        .iter()
        .map(|entry| entry.carrier)
        .collect::<BTreeSet<_>>();
    assert_eq!(names.len(), inventory.len());
    for required in [
        "SemanticId",
        "MusicalContext",
        "ExtensionValue",
        "MusicalDiagram",
        "RegionSupport",
        "MusicalRegion",
        "AnalysisSpec",
        "AnalysisOverlay",
        "AnalysisRealizationRequest",
        "TransformTerm",
        "TransformTraceStep",
        "RealizationRequest",
        "RealizationResult",
    ] {
        assert!(names.contains(required), "missing coverage for {required}");
    }
    let extensions = inventory
        .iter()
        .find(|entry| entry.carrier == "ExtensionValue")
        .unwrap();
    assert_eq!(
        extensions.unknown_extensions,
        UnknownExtensionBehavior::PreserveTypedFieldsRejectUnknownVariants
    );
}

#[test]
fn every_typed_identity_round_trips_without_wrapper_loss() {
    let harness = StructuralRoundTripHarness::new().unwrap();
    macro_rules! assert_id {
        ($type:ty, $seed:literal) => {{
            let value = <$type>::from_canonical_slice($seed);
            assert_eq!(harness.round_trip_identity(value).unwrap(), value);
        }};
    }
    let semantic = SemanticId::from_canonical_slice(
        neume_core::IdentityDomain::new("conformance.identity.v1"),
        b"semantic",
    );
    assert_eq!(harness.round_trip_identity(semantic).unwrap(), semantic);
    assert_id!(TheoryId, b"theory");
    assert_id!(ModelId, b"model");
    assert_id!(ContextId, b"context");
    assert_id!(DiagramId, b"diagram");
    assert_id!(EntityId, b"entity");
    assert_id!(RelationId, b"relation");
    assert_id!(RegionId, b"region");
    assert_id!(AnalysisId, b"analysis");
    assert_id!(TransformStepId, b"transform");
    assert_id!(RealizationId, b"realization");
    assert_id!(CorrespondenceId, b"correspondence");
    assert_id!(DerivationNodeId, b"derivation");
}

#[test]
fn one_subject_round_trips_context_diagram_region_analysis_and_request() {
    let subject = subject();
    let harness = StructuralRoundTripHarness::new().unwrap();
    assert_eq!(
        round_trip_context(&harness, &subject.context).unwrap(),
        subject.context
    );
    let diagram = harness
        .diagrams(&subject.context)
        .unwrap()
        .round_trip(&subject.diagram)
        .unwrap();
    assert_eq!(diagram, subject.diagram);
    assert_eq!(
        decode_entity(
            harness.diagram_schema(),
            &encode_entity(&subject.left),
            &subject.context,
        )
        .unwrap(),
        subject.left
    );
    assert_eq!(
        decode_relation(
            harness.diagram_schema(),
            &encode_relation(&subject.relation),
            &subject.context,
        )
        .unwrap(),
        subject.relation
    );

    let supports = [
        RegionSupport::Point(0),
        RegionSupport::Interval(FiniteInterval::new(0, 10).unwrap()),
        RegionSupport::Cycle(
            CyclicSupport::new(
                neume_core::CycleForm::new(
                    EIGHTH,
                    vec![2, 2, 3],
                    0,
                    vec![
                        StrokeClass::Anchor,
                        StrokeClass::Stressed,
                        StrokeClass::Open("tail".to_owned()),
                    ],
                )
                .unwrap(),
                [0, 4],
            )
            .unwrap(),
        ),
        RegionSupport::Hierarchy(
            HierarchyNode::root(
                "section",
                RegionSupport::Interval(FiniteInterval::new(0, 10).unwrap()),
            )
            .unwrap(),
        ),
        RegionSupport::LiveHorizon(LiveHorizon::open(0)),
        RegionSupport::Disjoint(
            DisjointSupport::new([RegionSupport::Point(-1), RegionSupport::Point(1)]).unwrap(),
        ),
    ];
    for support in supports {
        assert_eq!(
            decode_region_support(harness.region_schema(), &encode_region_support(&support))
                .unwrap(),
            support
        );
    }
    assert_eq!(
        harness
            .regions(&subject.context, &subject.diagram)
            .unwrap()
            .round_trip(&subject.region)
            .unwrap(),
        subject.region
    );

    let descriptive = analysis(&subject, "tonal-label", AnalysisStatus::Descriptive);
    let prescriptive = analysis(&subject, "voicing-plan", AnalysisStatus::Prescriptive);
    let mut overlay = AnalysisOverlay::new(&subject.region);
    overlay.add(descriptive.clone()).unwrap();
    overlay.add(prescriptive.clone()).unwrap();
    let analysis_codec = harness
        .analyses(&subject.context, &subject.diagram, &subject.region)
        .unwrap();
    assert_eq!(
        analysis_codec.round_trip_analysis(&descriptive).unwrap(),
        descriptive
    );
    assert_eq!(
        analysis_codec
            .decode_overlay(&encode_analysis_overlay(&overlay))
            .unwrap(),
        overlay
    );
    let decoded_spec = decode_analysis_spec(
        harness.analysis_schema(),
        &encode_analysis_spec(&prescriptive.spec()),
    )
    .unwrap();
    assert_eq!(
        Analysis::new(&subject.context, &subject.region, decoded_spec)
            .unwrap()
            .id(),
        prescriptive.id()
    );
    let request = overlay
        .select_for_realization(
            prescriptive.id(),
            RealizationKind::new("ensemble-voicing").unwrap(),
            payload([("voices", ExtensionValue::Count(4))]),
        )
        .unwrap();
    let decoded_request = decode_analysis_realization_request(
        harness.analysis_schema(),
        &encode_analysis_realization_request(&request),
        &subject.context,
        &subject.diagram,
        &subject.region,
        &overlay,
    )
    .unwrap();
    assert_eq!(decoded_request, request);
    assert_eq!(
        decode_analysis_derivation_edge(
            harness.analysis_schema(),
            &encode_analysis_derivation_edge(request.edge()),
            &request,
        )
        .unwrap(),
        request.edge()
    );
}

#[test]
fn context_subcarrier_codecs_share_the_canonical_harness_schema() {
    let subject = subject();
    let schema = StructuralRoundTripHarness::new().unwrap();
    assert_eq!(
        decode_theory_ref(
            schema.context_schema(),
            &encode_theory_ref(subject.context.theory())
        )
        .unwrap(),
        *subject.context.theory()
    );
    assert_eq!(
        decode_model_ref(
            schema.context_schema(),
            &encode_model_ref(subject.context.model()),
            subject.context.theory(),
        )
        .unwrap(),
        *subject.context.model()
    );
    assert_eq!(
        decode_model_requirements(
            schema.context_schema(),
            &encode_model_requirements(subject.context.model().requirements())
        )
        .unwrap(),
        *subject.context.model().requirements()
    );
    assert_eq!(
        decode_tuning_reference(
            schema.context_schema(),
            &encode_tuning_reference(subject.context.tuning().unwrap())
        )
        .unwrap(),
        *subject.context.tuning().unwrap()
    );
    assert_eq!(
        decode_temporal_context(
            schema.context_schema(),
            &encode_temporal_context(subject.context.temporal())
        )
        .unwrap(),
        *subject.context.temporal()
    );
    assert_eq!(
        decode_seed_path(
            schema.context_schema(),
            &encode_seed_path(subject.context.seed_path())
        )
        .unwrap(),
        *subject.context.seed_path()
    );
    assert_eq!(
        decode_ensemble_capabilities(
            schema.context_schema(),
            &encode_ensemble_capabilities(subject.context.ensemble())
        )
        .unwrap(),
        *subject.context.ensemble()
    );
}

#[test]
fn malformed_matrix_rejects_each_cross_family_failure_class() {
    let harness = StructuralRoundTripHarness::new().unwrap();
    let subject = subject();

    macro_rules! assert_schema_tampering_rejected {
        ($schema:expr, $validator:path) => {{
            let mut tampered = $schema.clone();
            let removed = tampered
                .vertices
                .keys()
                .next()
                .expect("canonical schema has a vertex")
                .clone();
            tampered.vertices.remove(&removed);
            assert!(
                $validator(&tampered).is_err(),
                "schema family silently accepted missing vertex {removed}"
            );
        }};
    }
    assert_schema_tampering_rejected!(harness.identity_schema(), validate_identity_schema);
    assert_schema_tampering_rejected!(harness.context_schema(), validate_context_schema);
    assert_schema_tampering_rejected!(harness.diagram_schema(), validate_diagram_schema);
    assert_schema_tampering_rejected!(harness.region_schema(), validate_region_schema);
    assert_schema_tampering_rejected!(harness.analysis_schema(), validate_analysis_schema);
    assert_schema_tampering_rejected!(harness.package_schema(), validate_package_schema);
    assert_schema_tampering_rejected!(harness.transform_schema(), validate_transform_schema);
    assert_schema_tampering_rejected!(harness.realization_schema(), validate_realization_schema);

    let mut extra_identity = encode_identity(EntityId::from_canonical_slice(b"entity"));
    let ModelValue::Map(fields) = &mut extra_identity else {
        unreachable!();
    };
    fields.insert("extra".to_owned(), ModelValue::Null);
    assert!(decode_identity::<EntityId>(harness.identity_schema(), &extra_identity).is_err());
    assert!(
        decode_identity::<RegionId>(
            harness.identity_schema(),
            &encode_identity(EntityId::from_canonical_slice(b"confused"))
        )
        .is_err()
    );

    let unknown_extension = record([
        (
            "kind".to_owned(),
            ModelValue::Str("future-unregistered-variant".to_owned()),
        ),
        ("value".to_owned(), ModelValue::Null),
    ]);
    assert!(decode_extension_value(harness.diagram_schema(), &unknown_extension).is_err());
    let mut noncanonical_payload = encode_extension_payload(&payload([
        ("a", ExtensionValue::Count(1)),
        ("b", ExtensionValue::Count(2)),
    ]));
    list_mut(field_mut(&mut noncanonical_payload, "fields")).reverse();
    assert!(decode_extension_payload(harness.diagram_schema(), &noncanonical_payload).is_err());

    let mut tampered_region = encode_musical_region(&subject.region);
    *field_mut(&mut tampered_region, "id") =
        encode_identity(RegionId::from_canonical_slice(b"tampered"));
    assert!(
        decode_musical_region(
            harness.region_schema(),
            &tampered_region,
            &subject.context,
            &subject.diagram,
        )
        .is_err()
    );

    let unknown_authority = record([
        (
            "kind".to_owned(),
            ModelValue::Str("unregistered-authority".to_owned()),
        ),
        ("value".to_owned(), record([])),
    ]);
    assert!(decode_analysis_authority(harness.analysis_schema(), &unknown_authority).is_err());
}

#[test]
fn region_leaf_codecs_cover_shared_core_carriers() {
    let harness = StructuralRoundTripHarness::new().unwrap();
    let range = TickRange {
        start: -20,
        end: 40,
    };
    assert_eq!(
        decode_tick_range(harness.region_schema(), &encode_tick_range(range)).unwrap(),
        range
    );
    let interval = FiniteInterval::try_from(range).unwrap();
    assert_eq!(
        decode_finite_interval(harness.region_schema(), &encode_finite_interval(interval)).unwrap(),
        interval
    );
    let horizon = LiveHorizon::new(1, Some(100)).unwrap();
    assert_eq!(
        decode_live_horizon(harness.region_schema(), &encode_live_horizon(horizon)).unwrap(),
        horizon
    );
}
