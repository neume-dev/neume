#![allow(missing_docs)]

use neume_core::{MidiEvent, Pattern};
use neume_dsl::{ExpandedProgram, NamedMaterialization, Program, schedule_with_realization};
use neume_package::{ComponentRequest, PackageValue, RegistrySnapshot, StableKey};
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

pub(crate) struct EchoScheduleEvidence {
    pub pattern: Pattern<MidiEvent>,
    pub realization: RealizationResult,
}

pub(crate) fn schedule(program: &Program, packages: &RegistrySnapshot) -> EchoScheduleEvidence {
    let realization = fixture_result();
    let boundary_result = realization.clone();
    let registry = packages.clone();
    let boundary = move |expanded: &ExpandedProgram| {
        let value = expanded
            .definitions
            .iter()
            .find_map(|(name, expression)| {
                (name == "call")
                    .then_some(expression.value.clone())
                    .flatten()
            })
            .ok_or_else(|| {
                "external echo binding `call` has no structural value"
                    .to_owned()
                    .into_boxed_str()
            })?;
        let realized = registry
            .invoke(&key("fixture.echo.realize"), &ComponentRequest::new(value))
            .map_err(|error| error.to_string().into_boxed_str())?;
        let pattern = echo_pattern(&realized)?;
        let plan = materialization(&boundary_result, pattern)?;
        Ok(vec![NamedMaterialization::new("call", plan)])
    };
    let scheduled = schedule_with_realization(program, packages, &boundary)
        .expect("downstream realization enters the generic scheduler");
    EchoScheduleEvidence {
        pattern: scheduled
            .voices
            .get("response")
            .expect("response voice schedules")
            .clone(),
        realization,
    }
}

fn echo_pattern(value: &PackageValue) -> Result<Pattern<MidiEvent>, Box<str>> {
    let PackageValue::List(events) = value else {
        return Err("echo realizer did not return an event list".into());
    };
    let events = events
        .iter()
        .enumerate()
        .map(|(index, event)| {
            let PackageValue::Record(fields) = event else {
                return Err("echo event is not a record".into());
            };
            let onset = match fields.get(&key("onset")) {
                Some(PackageValue::Integer(value)) => *value,
                _ => return Err("echo onset is not an integer".into()),
            };
            MidiEvent::new(
                onset.saturating_mul(480),
                360,
                60 + u8::try_from(index).map_err(|_| "echo fixture is too long")?,
                84,
                0,
            )
            .map_err(|error| error.to_string().into_boxed_str())
        })
        .collect::<Result<Vec<_>, Box<str>>>()?;
    Ok(Pattern::from_events(events, "cross-theory-external-echo"))
}

fn materialization(
    result: &RealizationResult,
    pattern: Pattern<MidiEvent>,
) -> Result<MaterializationPlan<MidiEvent>, Box<str>> {
    let concrete = result
        .traces()
        .first()
        .expect("fixture result has a concrete trace")
        .concrete_entity_id();
    let provenance = pattern
        .events()
        .iter()
        .enumerate()
        .map(|(index, event)| {
            OutputProvenance::from_result(
                result,
                OutputReference::Event(index),
                concrete,
                midi_payload(event),
                ExtensionPayload::new(),
            )
            .map_err(|error| error.to_string().into_boxed_str())
        })
        .collect::<Result<Vec<_>, _>>()?;
    MaterializationPlan::new(
        result,
        MaterializationDraft {
            pattern,
            controls: Vec::new(),
            provenance,
        },
    )
    .map_err(|error| error.to_string().into_boxed_str())
}

fn fixture_result() -> RealizationResult {
    let theory = TheoryRef::new("fixture.echo.theory", "1").expect("theory is valid");
    let model = ModelRef::new(
        &theory,
        "fixture.echo.model",
        "1",
        ModelContextRequirements::new(),
    )
    .expect("model is valid");
    let context = MusicalContext::builder(
        theory,
        model,
        TemporalContext::Free,
        DeterministicSeedPath::root(55),
    )
    .build()
    .expect("context is valid");
    let abstract_entity = Entity::new(
        &context,
        EntityKey::new("fixture.echo.abstract").expect("key is valid"),
        EntityKind::new("fixture.echo.call").expect("kind is valid"),
        ExtensionPayload::new(),
    );
    let abstract_id = abstract_entity.id();
    let mut abstract_builder = MusicalDiagram::builder(&context);
    abstract_builder
        .add_entity(abstract_entity)
        .expect("abstract entity inserts");
    let abstract_diagram = abstract_builder.build().expect("abstract diagram builds");
    let region = MusicalRegion::new(
        &abstract_diagram,
        RegionSupport::Interval(FiniteInterval::new(0, 1_440).expect("interval is valid")),
        [abstract_id],
        [],
    )
    .expect("region is valid");
    let package = PackageRef::new("org.example.echo", "1.0.0").expect("package is valid");
    let analysis = Analysis::new(
        &context,
        &region,
        AnalysisSpec::new(
            AnalysisFrameRef::new("fixture.echo.frame", "1").expect("frame is valid"),
            AnalysisKind::new("fixture.echo.call_and_response").expect("kind is valid"),
            ExtensionPayload::new(),
            AnalysisProvenance::new(
                AnalysisMethod::new("fixture.echo.authored").expect("method is valid"),
                package.clone(),
                [],
                ExtensionPayload::new(),
            )
            .expect("analysis provenance is valid"),
            AnalysisAuthority::Authored,
            AnalysisStatus::Prescriptive,
        ),
    )
    .expect("analysis is valid");
    let analysis_id = analysis.id();
    let mut overlay = AnalysisOverlay::new(&region);
    overlay.add(analysis).expect("analysis inserts");
    let selected = overlay
        .select_for_realization(
            analysis_id,
            RealizationKind::new("fixture.echo.response").expect("kind is valid"),
            ExtensionPayload::new(),
        )
        .expect("analysis selects");
    let sort = TransformSort::atom(TransformSortRef::new(
        package.clone(),
        context.model(),
        TransformSortName::new("call").expect("sort is valid"),
    ));
    let transform = TransformTerm::primitive(
        TransformSignature::new(sort.clone(), sort, TransformClass::TotalDeterministicPure),
        TransformName::new("fixture.echo.realize").expect("name is valid"),
        ExtensionPayload::new(),
        None,
    )
    .expect("transform is valid");
    let request = RealizationRequest::new(
        selected,
        RealizationRequestSpec::new(
            abstract_diagram.clone(),
            context.model().clone(),
            context.ensemble().clone(),
            transform,
            RealizationPolicy::new([], []).expect("empty policy is valid"),
            DeterministicSeedPath::root(56),
            provenance("fixture.echo.request"),
        ),
    )
    .expect("request is valid");
    let concrete_entity = Entity::new(
        &context,
        EntityKey::new("fixture.echo.concrete").expect("key is valid"),
        EntityKind::new("fixture.echo.response").expect("kind is valid"),
        ExtensionPayload::new(),
    );
    let concrete_id = concrete_entity.id();
    let mut concrete_builder = MusicalDiagram::builder(&context);
    concrete_builder
        .add_entity(concrete_entity)
        .expect("concrete entity inserts");
    let concrete = concrete_builder.build().expect("concrete diagram builds");
    let correspondence = CorrespondenceRecord::new(
        &abstract_diagram,
        &concrete,
        [CorrespondenceBranch::new(
            abstract_id,
            concrete_id,
            ExtensionPayload::new(),
        )],
        provenance("fixture.echo.correspondence"),
    )
    .expect("correspondence is valid");
    let trace_step = TransformTraceStep::new(
        request.id(),
        context.id(),
        request.transform().clone(),
        [abstract_id],
        [concrete_id],
        package,
        ExtensionPayload::new(),
    )
    .expect("trace step is valid");
    let derivation = DerivationStep::new(
        request.id(),
        [],
        trace_step.clone(),
        ExtensionPayload::new(),
        provenance("fixture.echo.derivation"),
    )
    .expect("derivation is valid");
    let trace = ConcreteEntityTrace::new(
        concrete_id,
        [abstract_id],
        correspondence.id(),
        derivation.id(),
        trace_step.id(),
    )
    .expect("concrete trace is valid");
    RealizationResult::new(
        &request,
        &abstract_diagram,
        concrete,
        correspondence,
        [derivation],
        [trace],
        [],
        ExactCost::zero(),
        [],
        provenance("fixture.echo.result"),
    )
    .expect("fixture realization is valid")
}

fn provenance(operation: &str) -> StructuralProvenance {
    StructuralProvenance::new(
        PackageRef::new("org.example.echo", "1.0.0").expect("package is valid"),
        StructuralOperation::new(operation).expect("operation is valid"),
        [ProvenanceSource::whole(
            SourceReference::new("cross_theory_external_echo").expect("source is valid"),
        )],
        ExtensionPayload::new(),
    )
    .expect("provenance is valid")
}

fn midi_payload(event: &MidiEvent) -> ExtensionPayload {
    ExtensionPayload::from_fields([
        ExtensionField::new(
            ExtensionKey::new("start").expect("key is valid"),
            ExtensionValue::Integer(event.start_tick()),
        ),
        ExtensionField::new(
            ExtensionKey::new("duration").expect("key is valid"),
            ExtensionValue::Integer(event.duration_ticks()),
        ),
        ExtensionField::new(
            ExtensionKey::new("pitch").expect("key is valid"),
            ExtensionValue::Integer(i64::from(event.pitch())),
        ),
    ])
    .expect("MIDI payload is valid")
}

fn key(value: &str) -> StableKey {
    StableKey::new(value).expect("fixture key is valid")
}
