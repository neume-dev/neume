#![allow(missing_docs)]

use std::collections::BTreeSet;

use neume_realize::{
    CandidateGeneratorRegistry, MaterializationRegistry, MaterializationUse, MaterializerName,
    RealizationEngine, RealizationPolicy, RealizationRequest, RealizationRequestSpec,
    SoftPolicyRegistry, StructuralOperation, StructuralProvenance,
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
    ArpeggioMotion, ChordSymbol, Doubling, KeyboardMaterializer, KeyboardVoicingGenerator,
    KeyboardVoicingPlan, KeyboardVoicingSpec, MidiRange, PhraseMotion, TonalChord, TopLine,
    VoicingTexture, register_keyboard_policy_evaluators,
};
use neume_transform::{
    TransformClass, TransformName, TransformSignature, TransformSort, TransformSortName,
    TransformSortRef, TransformTerm,
};

fn chord(value: &str) -> TonalChord {
    match ChordSymbol::parse(value)
        .expect("test chord parses")
        .into_sonority()
    {
        neume_tonal::TonalSonority::Chord(chord) => chord,
        neume_tonal::TonalSonority::Polychord(_) => panic!("test expects a chord"),
    }
}

fn context() -> MusicalContext {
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
        DeterministicSeedPath::root(91),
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
        PackageRef::new("org.neume.tonal.western", "1.0.0").expect("package is valid"),
        StructuralOperation::new(operation).expect("operation is valid"),
        [ProvenanceSource::whole(
            SourceReference::new("keyboard_voicing_test").expect("source is valid"),
        )],
        ExtensionPayload::new(),
    )
    .expect("provenance is valid")
}

fn request(
    context: &MusicalContext,
    chord: &TonalChord,
    position: usize,
    policy: RealizationPolicy,
) -> RealizationRequest {
    let entity = Entity::new(
        context,
        EntityKey::new(format!("chord.{position}")).expect("entity key is valid"),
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
        RegionSupport::Interval(FiniteInterval::new(0, 960).expect("interval is valid")),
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
                PackageRef::new("org.neume.tonal.western", "1.0.0").expect("package is valid"),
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
        PackageRef::new("org.neume.tonal.western", "1.0.0").expect("package is valid"),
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

fn notes(candidate: &neume_realize::GeneratedCandidate) -> Vec<u8> {
    let ExtensionValue::Sequence(values) = candidate
        .description()
        .get(&ExtensionKey::new("notes").expect("field key is valid"))
        .expect("notes exist")
    else {
        panic!("notes must be a sequence");
    };
    values
        .iter()
        .map(|value| {
            let ExtensionValue::Integer(note) = value else {
                panic!("note must be an integer");
            };
            u8::try_from(*note).expect("note fits u8")
        })
        .collect()
}

#[test]
fn one_high_level_plan_drives_global_search_and_materialization() {
    let progression = ["Dm7", "G7", "Cmaj7", "Am7"].map(chord).to_vec();
    let range = MidiRange::new(48, 84).expect("range is valid");
    let spec = KeyboardVoicingSpec::close(range)
        .with_texture(VoicingTexture::Drop2)
        .with_doubling(Doubling::Root)
        .with_motion(
            ArpeggioMotion::Ascending,
            PhraseMotion::Arpeggiate { step_ticks: 60 },
        );
    let plan = KeyboardVoicingPlan::new(progression.clone(), spec.clone())
        .expect("plan is valid")
        .with_maximum_candidates(24)
        .expect("bound is valid");
    let context = context();
    let policy = plan.realization_policy().expect("policy builds");
    let requests = progression
        .iter()
        .enumerate()
        .map(|(position, chord)| request(&context, chord, position, policy.clone()))
        .collect::<Vec<_>>();

    let mut generators = CandidateGeneratorRegistry::new();
    generators
        .register(KeyboardVoicingGenerator::new(context, plan.clone()).expect("generator builds"))
        .expect("generator registers");
    let mut hard = neume_realize::HardConstraintRegistry::new();
    let mut soft = SoftPolicyRegistry::new();
    register_keyboard_policy_evaluators(&mut hard, &mut soft).expect("policy evaluators register");
    let search = RealizationEngine::new(generators, hard, soft)
        .realize(&requests)
        .expect("global path search succeeds");

    assert_eq!(search.selected().len(), progression.len());
    assert!(search.summary().generated_candidates > search.selected().len());
    assert!(search.summary().evaluated_transitions > 0);
    for selected in search.selected() {
        let chosen = notes(selected.candidate());
        assert_eq!(chosen.len(), 4);
        assert!(chosen.windows(2).all(|pair| pair[0] <= pair[1]));
        assert!(chosen.iter().all(|note| range.contains(*note)));
    }
    assert!(
        search
            .named_costs()
            .iter()
            .any(|cost| { cost.policy().as_str() == "neume.tonal.keyboard.policy.voice_leading" })
    );

    let mut materializers = MaterializationRegistry::new();
    materializers
        .register(
            KeyboardMaterializer::new(960, 88, 0, spec.arpeggio, spec.phrase)
                .expect("materializer builds"),
        )
        .expect("materializer registers");
    let name = MaterializerName::new("neume.tonal.keyboard.materializer.midi")
        .expect("materializer name is valid");
    for (position, request) in requests.iter().enumerate() {
        let result = search
            .finalize(position, request)
            .expect("selection finalizes");
        let materialized = materializers
            .materialize(&name, &result)
            .expect("selected chord materializes");
        let playback = materialized.for_use(MaterializationUse::Playback);
        assert_eq!(playback.pattern().len(), 4);
        assert_eq!(playback.provenance().len(), 4);
        assert_eq!(
            playback
                .pattern()
                .events()
                .iter()
                .map(neume_core::MidiEvent::pitch)
                .collect::<BTreeSet<_>>(),
            notes(search.selected()[position].candidate())
                .into_iter()
                .collect()
        );
    }
}

#[test]
fn textures_inversions_shells_spreads_and_top_lines_are_structural() {
    let range = MidiRange::new(36, 96).expect("range is valid");
    for texture in [
        VoicingTexture::Close,
        VoicingTexture::Open,
        VoicingTexture::Drop2,
        VoicingTexture::Drop3,
        VoicingTexture::Shell,
        VoicingTexture::Spread,
    ] {
        let plan = KeyboardVoicingPlan::new(
            vec![chord("Cmaj13")],
            KeyboardVoicingSpec::close(range)
                .with_texture(texture)
                .with_top_line(TopLine::PitchClass("E".parse().expect("pitch is valid"))),
        )
        .expect("plan builds");
        assert!(!plan.candidates(0).expect("candidates enumerate").is_empty());
        let policy = plan.realization_policy().expect("policy builds");
        assert!(policy.hard_constraints().iter().any(|constraint| {
            constraint.kind().as_str() == "neume.tonal.keyboard.constraint.top_line"
        }));
    }
}
