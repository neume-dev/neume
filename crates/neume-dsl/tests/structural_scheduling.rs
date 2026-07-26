//! Executable contract for the typed structure -> realization -> pattern boundary.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use neume_core::{MidiEvent, Pattern};
use neume_dsl::{
    ExpandedProgram, NamedMaterialization, ScheduleError, parse, schedule_with_realization,
};
use neume_package::{PackageRegistry, RegistryId};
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

fn registry() -> neume_package::RegistrySnapshot {
    PackageRegistry::new(RegistryId::new("fixture.dsl-boundary").unwrap()).snapshot()
}

const SOURCE: &str = concat!(
    "harmony 'structure' = [60]\n",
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
    assert_eq!(retained.plan().id(), source_plan_id);
    assert_eq!(retained.plan().pattern().events()[0].pitch(), 60);
    assert!(Arc::ptr_eq(
        &retained.shared_plan(),
        &retained.shared_plan()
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
        "harmony 'structure' = [60]\n",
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
    let program = parse("harmony 'structure' = [missing.constructor(60)]\n").unwrap();
    assert!(matches!(
        schedule_with_realization(&program, &registry(), &boundary),
        Err(ScheduleError::Elaboration { .. })
    ));
    assert!(!called.load(Ordering::SeqCst));
}
