//! Executable contract for the typed structure -> realization -> pattern boundary.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use neume_core::{MidiEvent, Pattern};
use neume_dsl::{
    ExpandedProgram, MaterializationSequenceError, NamedMaterialization,
    NamedMaterializationSegment, ScheduleError, parse, schedule_with_realization,
};
use neume_package::{
    ComponentContract, ComponentError, ComponentImplementation, ComponentKind, ComponentRequest,
    ObjectSort, PackageContract, PackageDefinition, PackageId, PackageRegistry, PackageValue,
    PackageVersion, RegistryId, StableKey,
};
use neume_realize::{
    ConcreteEntityTrace, CorrespondenceBranch, CorrespondenceRecord, DerivationStep, ExactCost,
    MaterializationDraft, MaterializationPlan, OutputProvenance, OutputReference,
    RealizationPolicy, RealizationRequest, RealizationRequestSpec, RealizationResult,
    StructuralOperation, StructuralProvenance,
};
use neume_structure::{
    Analysis, AnalysisAuthority, AnalysisFrameRef, AnalysisKind, AnalysisMethod, AnalysisOverlay,
    AnalysisProvenance, AnalysisSpec, AnalysisStatus, DeterministicSeedPath, Entity, EntityKey,
    EntityKind, ExtensionField, ExtensionKey, ExtensionPayload, ExtensionValue, FiniteInterval,
    ModelContextRequirements, ModelRef, MusicalContext, MusicalDiagram, MusicalRegion, PackageRef,
    ProvenanceSource, RealizationKind, RegionSupport, SourceReference, TemporalContext, TheoryRef,
};
use neume_transform::{
    TransformClass, TransformName, TransformSignature, TransformSort, TransformSortName,
    TransformSortRef, TransformTerm, TransformTraceStep,
};

fn provenance(operation: &str) -> StructuralProvenance {
    StructuralProvenance::new(
        PackageRef::new("fixture.package", "1").unwrap(),
        StructuralOperation::new(operation).unwrap(),
        [ProvenanceSource::whole(
            SourceReference::new("fixture.source").unwrap(),
        )],
        ExtensionPayload::new(),
    )
    .unwrap()
}

fn one_entity_diagram(
    context: &MusicalContext,
    key: &str,
) -> (MusicalDiagram, neume_structure::EntityId) {
    let entity = Entity::new(
        context,
        EntityKey::new(key).unwrap(),
        EntityKind::new("fixture.entity").unwrap(),
        ExtensionPayload::new(),
    );
    let id = entity.id();
    let mut builder = MusicalDiagram::builder(context);
    builder.add_entity(entity).unwrap();
    (builder.build().unwrap(), id)
}

fn realization_result() -> RealizationResult {
    let theory = TheoryRef::new("fixture.theory", "1").unwrap();
    let model = ModelRef::new(
        &theory,
        "fixture.model",
        "1",
        ModelContextRequirements::new(),
    )
    .unwrap();
    let context = MusicalContext::builder(
        theory,
        model,
        TemporalContext::Free,
        DeterministicSeedPath::root(7),
    )
    .build()
    .unwrap();
    let (abstract_diagram, abstract_id) = one_entity_diagram(&context, "abstract");
    let (concrete_diagram, concrete_id) = one_entity_diagram(&context, "concrete");
    let region = MusicalRegion::new(
        &abstract_diagram,
        RegionSupport::Interval(FiniteInterval::new(0, 960).unwrap()),
        [abstract_id],
        [],
    )
    .unwrap();
    let analysis = Analysis::new(
        &context,
        &region,
        AnalysisSpec::new(
            AnalysisFrameRef::new("fixture.frame", "1").unwrap(),
            AnalysisKind::new("fixture.analysis").unwrap(),
            ExtensionPayload::new(),
            AnalysisProvenance::new(
                AnalysisMethod::new("fixture.method").unwrap(),
                PackageRef::new("fixture.package", "1").unwrap(),
                [],
                ExtensionPayload::new(),
            )
            .unwrap(),
            AnalysisAuthority::Authored,
            AnalysisStatus::Prescriptive,
        ),
    )
    .unwrap();
    let analysis_id = analysis.id();
    let mut overlay = AnalysisOverlay::new(&region);
    overlay.add(analysis).unwrap();
    let selected = overlay
        .select_for_realization(
            analysis_id,
            RealizationKind::new("fixture.realization").unwrap(),
            ExtensionPayload::new(),
        )
        .unwrap();
    let sort = TransformSort::atom(TransformSortRef::new(
        PackageRef::new("fixture.package", "1").unwrap(),
        context.model(),
        TransformSortName::new("material").unwrap(),
    ));
    let transform = TransformTerm::primitive(
        TransformSignature::new(sort.clone(), sort, TransformClass::TotalDeterministicPure),
        TransformName::new("realize").unwrap(),
        ExtensionPayload::new(),
        None,
    )
    .unwrap();
    let request = RealizationRequest::new(
        selected,
        RealizationRequestSpec::new(
            abstract_diagram.clone(),
            context.model().clone(),
            context.ensemble().clone(),
            transform,
            RealizationPolicy::new([], []).unwrap(),
            DeterministicSeedPath::root(11),
            provenance("request"),
        ),
    )
    .unwrap();
    let correspondence = CorrespondenceRecord::new(
        &abstract_diagram,
        &concrete_diagram,
        [CorrespondenceBranch::new(
            abstract_id,
            concrete_id,
            ExtensionPayload::new(),
        )],
        provenance("correspond"),
    )
    .unwrap();
    let trace_step = TransformTraceStep::new(
        request.id(),
        context.id(),
        request.transform().clone(),
        [abstract_id],
        [concrete_id],
        PackageRef::new("fixture.package", "1").unwrap(),
        ExtensionPayload::new(),
    )
    .unwrap();
    let derivation = DerivationStep::new(
        request.id(),
        [],
        trace_step.clone(),
        ExtensionPayload::new(),
        provenance("derive"),
    )
    .unwrap();
    let trace = ConcreteEntityTrace::new(
        concrete_id,
        [abstract_id],
        correspondence.id(),
        derivation.id(),
        trace_step.id(),
    )
    .unwrap();
    RealizationResult::new(
        &request,
        &abstract_diagram,
        concrete_diagram,
        correspondence,
        [derivation],
        [trace],
        [],
        ExactCost::zero(),
        [],
        provenance("result"),
    )
    .unwrap()
}

fn midi_payload(event: &MidiEvent) -> ExtensionPayload {
    ExtensionPayload::from_fields([
        ExtensionField::new(
            ExtensionKey::new("start").unwrap(),
            ExtensionValue::Integer(event.start_tick()),
        ),
        ExtensionField::new(
            ExtensionKey::new("duration").unwrap(),
            ExtensionValue::Integer(event.duration_ticks()),
        ),
        ExtensionField::new(
            ExtensionKey::new("pitch").unwrap(),
            ExtensionValue::Integer(i64::from(event.pitch())),
        ),
        ExtensionField::new(
            ExtensionKey::new("velocity").unwrap(),
            ExtensionValue::Integer(i64::from(event.velocity())),
        ),
        ExtensionField::new(
            ExtensionKey::new("channel").unwrap(),
            ExtensionValue::Integer(i64::from(event.channel())),
        ),
    ])
    .unwrap()
}

fn plan(pitch: u8) -> MaterializationPlan<MidiEvent> {
    let result = realization_result();
    let concrete = result.traces()[0].concrete_entity_id();
    let event = MidiEvent::new(0, 480, pitch, 96, 0).unwrap();
    let provenance = OutputProvenance::from_result(
        &result,
        OutputReference::Event(0),
        concrete,
        midi_payload(&event),
        ExtensionPayload::new(),
    )
    .unwrap();
    MaterializationPlan::new(
        &result,
        MaterializationDraft {
            pattern: Pattern::from_events([event], "fixture"),
            controls: Vec::new(),
            provenance: vec![provenance],
        },
    )
    .unwrap()
}

#[derive(Clone)]
struct FixtureComponent {
    key: StableKey,
}

impl ComponentImplementation for FixtureComponent {
    fn key(&self) -> StableKey {
        self.key.clone()
    }

    fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
        Ok(PackageValue::Record(request.parameters.clone()))
    }
}

fn registry() -> neume_package::RegistrySnapshot {
    let package = PackageId::new("org.test.structural").unwrap();
    let structure_sort = StableKey::new("org.test.structural.structure").unwrap();
    let event_sort = StableKey::new("org.test.structural.event").unwrap();
    let constructor = ComponentContract::new(
        StableKey::new("org.test.structural.make_structure").unwrap(),
        ComponentKind::Constructor,
        "fixture abstract structure",
        "Structural-boundary tests.",
        "Supply a finite fixture structure.",
    )
    .with_output_sort(structure_sort.clone());
    let realizer = ComponentContract::new(
        StableKey::new("org.test.structural.render_structure").unwrap(),
        ComponentKind::Realizer,
        "fixture structural realizer",
        "Fixture structure values.",
        "Realize the fixture structure through the test boundary.",
    )
    .with_input_sort(structure_sort.clone())
    .with_output_sort(event_sort.clone());
    let mut contract = PackageContract::new(
        package,
        PackageVersion::new(1, 0, 0),
        "structural scheduling boundary fixture",
    );
    contract.vocabulary.object_sorts.extend([
        ObjectSort {
            key: structure_sort,
            description: "abstract fixture structure".to_owned(),
        },
        ObjectSort {
            key: event_sort,
            description: "concrete fixture event".to_owned(),
        },
    ]);
    contract.constructors.push(constructor.clone());
    contract.realizers.push(realizer.clone());
    let definition = PackageDefinition::new(contract)
        .with_component(FixtureComponent {
            key: constructor.key,
        })
        .with_component(FixtureComponent { key: realizer.key });
    let mut registry = PackageRegistry::new(RegistryId::new("fixture.dsl-boundary").unwrap());
    registry.register(definition).unwrap()
}

const SOURCE: &str = concat!(
    "use org.test.structural exposing [make_structure, render_structure]\n",
    "structure = realize(make_structure(value=60), with=render_structure(), seed=7)\n",
    "voice lead on default = structure |> transpose(2)\n",
);

#[test]
fn realized_structure_enters_generic_pattern_scheduling_and_retains_its_plan() {
    let source_plan = plan(60);
    let source_plan_id = source_plan.id();
    let boundary = move |expanded: &ExpandedProgram| {
        assert_eq!(expanded.definitions.len(), 1);
        assert_eq!(expanded.definitions[0].0, "structure");
        Ok(vec![NamedMaterialization::new(
            "structure",
            source_plan.clone(),
        )])
    };
    let schedule =
        schedule_with_realization(&parse(SOURCE).unwrap(), &registry(), &boundary).unwrap();

    assert_eq!(schedule.voices["lead"].events()[0].pitch(), 62);
    let retained = &schedule.materializations["structure"];
    let segment = &retained.segments()[0];
    assert_eq!(segment.plan().id(), source_plan_id);
    assert_eq!(segment.plan().pattern().events()[0].pitch(), 60);
    assert!(Arc::ptr_eq(&segment.shared_plan(), &segment.shared_plan()));
}

#[test]
fn one_abstract_path_accepts_distinct_registered_policy_results() {
    let program = parse(SOURCE).unwrap();
    let packages = registry();
    let low_register =
        |_: &ExpandedProgram| Ok(vec![NamedMaterialization::new("structure", plan(48))]);
    let high_register =
        |_: &ExpandedProgram| Ok(vec![NamedMaterialization::new("structure", plan(72))]);

    let low = schedule_with_realization(&program, &packages, &low_register).unwrap();
    let high = schedule_with_realization(&program, &packages, &high_register).unwrap();

    assert_eq!(low.voices["lead"].events()[0].pitch(), 50);
    assert_eq!(high.voices["lead"].events()[0].pitch(), 74);
    assert_ne!(
        low.materializations["structure"].segments()[0].plan().id(),
        high.materializations["structure"].segments()[0].plan().id(),
    );
}

#[test]
fn timed_plan_sequences_preserve_each_result_and_feed_one_pattern_binding() {
    let sequence = NamedMaterialization::sequence(
        "structure",
        vec![
            NamedMaterializationSegment::new(0, plan(48)).unwrap(),
            NamedMaterializationSegment::new(480, plan(72)).unwrap(),
        ],
    )
    .unwrap();
    let boundary = move |_: &ExpandedProgram| Ok(vec![sequence.clone()]);
    let schedule =
        schedule_with_realization(&parse(SOURCE).unwrap(), &registry(), &boundary).unwrap();

    let events = schedule.voices["lead"].events();
    assert_eq!(
        events.iter().map(MidiEvent::start_tick).collect::<Vec<_>>(),
        [0, 480],
    );
    assert_eq!(
        events.iter().map(MidiEvent::pitch).collect::<Vec<_>>(),
        [50, 74],
    );
    let retained = &schedule.materializations["structure"];
    assert_eq!(retained.segments().len(), 2);
    assert_eq!(retained.segments()[1].offset_ticks(), 480);
    assert_ne!(
        retained.segments()[0].plan().id(),
        retained.segments()[1].plan().id(),
    );
}

#[test]
fn timed_plan_sequences_reject_empty_negative_and_duplicate_placements() {
    assert!(matches!(
        NamedMaterialization::sequence("structure", Vec::new()),
        Err(MaterializationSequenceError::Empty)
    ));
    assert!(matches!(
        NamedMaterializationSegment::new(-1, plan(60)),
        Err(MaterializationSequenceError::NegativeOffset { offset_ticks: -1 })
    ));
    let shared = plan(60);
    assert!(matches!(
        NamedMaterialization::sequence(
            "structure",
            vec![
                NamedMaterializationSegment::new(0, shared.clone()).unwrap(),
                NamedMaterializationSegment::new(0, shared).unwrap(),
            ],
        ),
        Err(MaterializationSequenceError::DuplicateSegment)
    ));
}

#[test]
fn every_structural_binding_requires_exactly_one_known_plan() {
    let program = parse(SOURCE).unwrap();
    let packages = registry();

    let missing = |_: &ExpandedProgram| Ok(Vec::new());
    assert!(matches!(
        schedule_with_realization(&program, &packages, &missing),
        Err(ScheduleError::MissingMaterialization { binding })
            if binding == "structure"
    ));

    let duplicate = |_: &ExpandedProgram| {
        Ok(vec![
            NamedMaterialization::new("structure", plan(60)),
            NamedMaterialization::new("structure", plan(61)),
        ])
    };
    assert!(matches!(
        schedule_with_realization(&program, &packages, &duplicate),
        Err(ScheduleError::DuplicateMaterializedBinding { binding })
            if binding == "structure"
    ));

    let unknown = |_: &ExpandedProgram| {
        Ok(vec![NamedMaterialization::new(
            "not-a-definition",
            plan(60),
        )])
    };
    assert!(matches!(
        schedule_with_realization(&program, &packages, &unknown),
        Err(ScheduleError::UnknownMaterializedBinding { binding })
            if binding == "not-a-definition"
    ));
}

#[test]
fn elaboration_and_realization_finish_before_pattern_scheduling() {
    let called = AtomicBool::new(false);
    let boundary = |_: &ExpandedProgram| {
        called.store(true, Ordering::SeqCst);
        Err::<Vec<NamedMaterialization>, Box<str>>("no admissible global path".into())
    };
    let program = parse(concat!(
        "use org.test.structural exposing [make_structure, render_structure]\n",
        "structure = realize(make_structure(value=60), with=render_structure(), seed=7)\n",
        "voice lead on default = structure |> nonexistent_transform\n",
    ))
    .unwrap();
    assert!(matches!(
        schedule_with_realization(&program, &registry(), &boundary),
        Err(ScheduleError::StructuralRealization { detail })
            if detail.as_ref() == "no admissible global path"
    ));
    assert!(called.load(Ordering::SeqCst));
}

#[test]
fn elaboration_failure_never_enters_the_realizer() {
    let called = AtomicBool::new(false);
    let boundary = |_: &ExpandedProgram| {
        called.store(true, Ordering::SeqCst);
        Ok(Vec::new())
    };
    let program = parse("structure = [missing.constructor(60)]\n").unwrap();
    let error = schedule_with_realization(&program, &registry(), &boundary).unwrap_err();
    let ScheduleError::Elaboration { diagnostics, .. } = error else {
        panic!("expected typed elaboration failure");
    };
    assert_eq!(diagnostics[0].code.as_ref(), "dsl.unknown-package-alias");
    assert!(!called.load(Ordering::SeqCst));
}
