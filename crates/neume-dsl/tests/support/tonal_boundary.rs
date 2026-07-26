//! Test composition root for the typed Western-tonal scheduling boundary.
//!
//! This is deliberately outside `neume-dsl`: applications choose and inject
//! package-specific transform, realization, and materialization registries.

use neume_dsl::{
    ExpandedProgram, NamedMaterialization, NamedMaterializationSegment, Program, Schedule,
    schedule_with_realization,
};
use neume_package::{PackageRegistry, RegistryId, RegistrySnapshot};
use neume_realize::{
    CandidateGeneratorRegistry, MaterializationRegistry, RealizationEngine, RealizationPolicy,
    RealizationRequest, RealizationRequestSpec, SoftPolicyRegistry, StructuralOperation,
    StructuralProvenance,
};
use neume_structure::{
    Analysis, AnalysisAuthority, AnalysisFrameRef, AnalysisKind, AnalysisMethod, AnalysisOverlay,
    AnalysisProvenance, AnalysisSpec, AnalysisStatus, DeterministicSeedPath, EnsembleCapabilities,
    Entity, EntityKey, EntityKind, ExtensionField, ExtensionKey, ExtensionPayload, ExtensionText,
    ExtensionValue, FiniteInterval, ModelContextRequirements, ModelRef, MusicalContext,
    MusicalDiagram, MusicalRegion, PackageRef, ProvenanceSource, RealizationKind, RegionSupport,
    SourceReference, TemporalContext, TheoryRef,
};
use neume_tonal::{
    ChordSymbol, KeyboardMaterializationSpec, KeyboardVoicingPlan, TonalChord,
    decode_keyboard_voicing_plan, register_keyboard_runtime, tonal_package_definition,
};
use neume_transform::{
    TransformClass, TransformName, TransformSignature, TransformSort, TransformSortName,
    TransformSortRef, TransformTerm,
};

const PACKAGE: &str = "org.neume.tonal.western";
const BAR_TICKS: i64 = 1_920;

fn package_registry() -> RegistrySnapshot {
    let mut registry =
        PackageRegistry::new(RegistryId::new("test.dsl.tonal").expect("registry id is valid"));
    registry
        .register(tonal_package_definition().expect("tonal package builds"))
        .expect("canonical tonal package registers")
}

fn keyboard_plan(program: &ExpandedProgram) -> Result<KeyboardVoicingPlan, String> {
    let value = program
        .definitions
        .iter()
        .find_map(|(name, expression)| {
            (name == "keyboard_plan")
                .then_some(expression.value.as_ref())
                .flatten()
        })
        .ok_or_else(|| {
            "typed tonal example has no structural `keyboard_plan` definition".to_owned()
        })?;
    decode_keyboard_voicing_plan(value).map_err(|error| error.to_string())
}

fn musical_context() -> MusicalContext {
    let theory = TheoryRef::new("neume.tonal.theory", "1").expect("theory is valid");
    let model = ModelRef::new(
        &theory,
        "neume.tonal.model.keyboard",
        "1",
        ModelContextRequirements::new(),
    )
    .expect("model is valid");
    MusicalContext::builder(
        theory,
        model,
        TemporalContext::Free,
        DeterministicSeedPath::root(23),
    )
    .with_ensemble(
        EnsembleCapabilities::new()
            .with_max_simultaneous_entities(8)
            .expect("polyphony is valid"),
    )
    .build()
    .expect("context is valid")
}

fn provenance(operation: &str) -> StructuralProvenance {
    StructuralProvenance::new(
        PackageRef::new(PACKAGE, "1.0.0").expect("package is valid"),
        StructuralOperation::new(operation).expect("operation is valid"),
        [ProvenanceSource::whole(
            SourceReference::new("examples/gis_walk.neu").expect("source is valid"),
        )],
        ExtensionPayload::new(),
    )
    .expect("provenance is valid")
}

fn realization_request(
    context: &MusicalContext,
    chord: &TonalChord,
    position: usize,
    policy: RealizationPolicy,
) -> RealizationRequest {
    let entity = Entity::new(
        context,
        EntityKey::new(format!("plr_path.{position}")).expect("entity key is valid"),
        EntityKind::new("neume.tonal.chord").expect("entity kind is valid"),
        ExtensionPayload::from_fields([ExtensionField::new(
            ExtensionKey::new("symbol").expect("field key is valid"),
            ExtensionValue::Text(
                ExtensionText::new(ChordSymbol::from(chord.clone()).emit())
                    .expect("symbol text is valid"),
            ),
        )])
        .expect("payload is valid"),
    );
    let entity_id = entity.id();
    let mut builder = MusicalDiagram::builder(context);
    builder.add_entity(entity).expect("entity inserts");
    let diagram = builder.build().expect("diagram builds");
    let region = MusicalRegion::new(
        &diagram,
        RegionSupport::Interval(FiniteInterval::new(0, BAR_TICKS).expect("bar interval is valid")),
        [entity_id],
        [],
    )
    .expect("region is valid");
    let analysis = Analysis::new(
        context,
        &region,
        AnalysisSpec::new(
            AnalysisFrameRef::new("neume.tonal.frame", "1").expect("frame is valid"),
            AnalysisKind::new("neume.tonal.keyboard_voicing").expect("analysis kind is valid"),
            ExtensionPayload::new(),
            AnalysisProvenance::new(
                AnalysisMethod::new("neume.tonal.authored").expect("method is valid"),
                PackageRef::new(PACKAGE, "1.0.0").expect("package is valid"),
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
            RealizationKind::new("neume.tonal.keyboard").expect("kind is valid"),
            ExtensionPayload::new(),
        )
        .expect("analysis selects");
    let sort = TransformSort::atom(TransformSortRef::new(
        PackageRef::new(PACKAGE, "1.0.0").expect("package is valid"),
        context.model(),
        TransformSortName::new("chord").expect("sort is valid"),
    ));
    let transform = TransformTerm::primitive(
        TransformSignature::new(sort.clone(), sort, TransformClass::TotalDeterministicPure),
        TransformName::new("neume.tonal.realize.keyboard").expect("transform name is valid"),
        ExtensionPayload::new(),
        None,
    )
    .expect("transform term is valid");
    RealizationRequest::new(
        selected,
        RealizationRequestSpec::new(
            diagram,
            context.model().clone(),
            context.ensemble().clone(),
            transform,
            policy,
            DeterministicSeedPath::root(100 + u64::try_from(position).expect("position fits u64")),
            provenance("keyboard.request"),
        ),
    )
    .expect("request is valid")
}

fn materialize(program: &ExpandedProgram) -> Result<Vec<NamedMaterialization>, Box<str>> {
    let plan = keyboard_plan(program).map_err(String::into_boxed_str)?;
    let progression = plan.progression().to_vec();
    let context = musical_context();
    let policy = plan
        .realization_policy()
        .map_err(|error| error.to_string().into_boxed_str())?;
    let requests = progression
        .iter()
        .enumerate()
        .map(|(position, chord)| realization_request(&context, chord, position, policy.clone()))
        .collect::<Vec<_>>();

    let mut generators = CandidateGeneratorRegistry::new();
    let mut hard = neume_realize::HardConstraintRegistry::new();
    let mut soft = SoftPolicyRegistry::new();
    let mut materializers = MaterializationRegistry::new();
    let registration = register_keyboard_runtime(
        &plan,
        context,
        KeyboardMaterializationSpec::new(BAR_TICKS, 76, 0)
            .map_err(|error| error.to_string().into_boxed_str())?,
        &mut generators,
        &mut hard,
        &mut soft,
        &mut materializers,
    )
    .map_err(|error| error.to_string().into_boxed_str())?;
    let search = RealizationEngine::new(generators, hard, soft)
        .realize(&requests)
        .map_err(|error| error.to_string().into_boxed_str())?;

    let segments = requests
        .iter()
        .enumerate()
        .map(|(position, request)| {
            let result = search
                .finalize(position, request)
                .map_err(|error| error.to_string().into_boxed_str())?;
            let plan = materializers
                .materialize(registration.materializer(), &result)
                .map_err(|error| error.to_string().into_boxed_str())?;
            let offset = BAR_TICKS
                .checked_mul(i64::try_from(position).expect("position fits i64"))
                .ok_or_else(|| {
                    "PLR progression offset overflow"
                        .to_owned()
                        .into_boxed_str()
                })?;
            NamedMaterializationSegment::new(offset, plan)
                .map_err(|error| error.to_string().into_boxed_str())
        })
        .collect::<Result<Vec<_>, Box<str>>>()?;
    NamedMaterialization::sequence("keyboard_plan", segments)
        .map(|materialization| vec![materialization])
        .map_err(|error| error.to_string().into_boxed_str())
}

pub(crate) fn schedule(program: &Program) -> Result<Schedule, String> {
    let packages = package_registry();
    schedule_with_realization(program, &packages, &materialize)
        .map_err(|error| format!("schedule: {error}"))
}
