#![allow(missing_docs)]

use std::collections::{BTreeMap, BTreeSet};

use neume_constraint::{ViolationKind, VoiceId};
use neume_core::{MidiEvent, Pattern};
use neume_genres::{
    CounterpointHarmony, CounterpointMaterializer, CounterpointPlan, CounterpointSpec,
    ManualVoiceAnchor, SatbRanges, SatbVoice, VoiceRange, counterpoint_candidate_harmony,
    counterpoint_candidate_history, counterpoint_candidate_notes, satb_rule_set,
};
use neume_realize::{
    CandidateGeneratorRegistry, HardConstraintRegistry, MaterializationRegistry,
    MaterializationUse, MaterializerName, RealizationAnchor, RealizationEngine, RealizationPolicy,
    RealizationRequest, RealizationRequestSpec, SoftPolicyRegistry, StructuralOperation,
    StructuralProvenance,
};
use neume_structure::{
    Analysis, AnalysisAuthority, AnalysisFrameRef, AnalysisKind, AnalysisMethod, AnalysisOverlay,
    AnalysisProvenance, AnalysisSpec, AnalysisStatus, DeterministicSeedPath, EnsembleCapabilities,
    Entity, EntityId, EntityKey, EntityKind, ExtensionPayload, FiniteInterval,
    ModelContextRequirements, ModelRef, MusicalContext, MusicalDiagram, MusicalRegion, PackageRef,
    ProvenanceSource, RealizationKind, RegionSupport, SourceReference, TemporalContext, TheoryRef,
};
use neume_transform::{
    TransformClass, TransformName, TransformSignature, TransformSort, TransformSortName,
    TransformSortRef, TransformTerm,
};

fn voice(notes: &[u8]) -> Pattern<MidiEvent> {
    Pattern::from_events(
        notes.iter().enumerate().map(|(position, pitch)| {
            MidiEvent::new(
                i64::try_from(position)
                    .expect("position fits")
                    .saturating_mul(480),
                480,
                *pitch,
                96,
                0,
            )
            .expect("fixture event is valid")
        }),
        "counterpoint-fixture",
    )
}

fn voices(frames: &[[u8; 4]]) -> BTreeMap<String, Pattern<MidiEvent>> {
    BTreeMap::from([
        (
            "bass".to_owned(),
            voice(&frames.iter().map(|frame| frame[0]).collect::<Vec<_>>()),
        ),
        (
            "tenor".to_owned(),
            voice(&frames.iter().map(|frame| frame[1]).collect::<Vec<_>>()),
        ),
        (
            "alto".to_owned(),
            voice(&frames.iter().map(|frame| frame[2]).collect::<Vec<_>>()),
        ),
        (
            "soprano".to_owned(),
            voice(&frames.iter().map(|frame| frame[3]).collect::<Vec<_>>()),
        ),
    ])
}

fn wide_ranges() -> Vec<(VoiceId, u8, u8)> {
    SatbVoice::ALL
        .into_iter()
        .map(|voice| (VoiceId::from(voice.as_str()), 0, 127))
        .collect()
}

#[derive(Clone, Copy)]
enum ExpectedViolation {
    Crossing,
    Spacing,
    Parallel,
    Hidden,
    Leap,
    Preparation,
    Displacement,
}

impl ExpectedViolation {
    fn matches(self, kind: &ViolationKind) -> bool {
        matches!(
            (self, kind),
            (Self::Crossing, ViolationKind::Crossing)
                | (Self::Spacing, ViolationKind::Spacing { .. })
                | (Self::Parallel, ViolationKind::Parallel { .. })
                | (Self::Hidden, ViolationKind::Hidden { .. })
                | (Self::Leap, ViolationKind::Leap { .. })
                | (
                    Self::Preparation,
                    ViolationKind::UnpreparedDissonance { .. }
                )
                | (Self::Displacement, ViolationKind::Displacement { .. })
        )
    }
}

#[test]
fn four_part_fixtures_cover_every_required_rule_family() {
    let fux = satb_rule_set("fux_species", wide_ranges()).expect("Fux rules exist");
    let chorale =
        satb_rule_set("chorale_voice_leading", wide_ranges()).expect("chorale rules exist");

    let fixtures = [
        (
            "crossing",
            fux.check(&voices(&[[48, 55, 60, 67], [48, 62, 60, 67]])),
            ExpectedViolation::Crossing,
        ),
        (
            "spacing",
            fux.check(&voices(&[[48, 61, 65, 72]])),
            ExpectedViolation::Spacing,
        ),
        (
            "parallels",
            fux.check(&voices(&[[48, 52, 60, 55], [50, 53, 62, 57]])),
            ExpectedViolation::Parallel,
        ),
        (
            "hidden intervals",
            fux.check(&voices(&[[48, 55, 60, 52], [50, 55, 60, 57]])),
            ExpectedViolation::Hidden,
        ),
        (
            "leaps",
            fux.check(&voices(&[
                [48, 55, 60, 67],
                [56, 55, 60, 67],
                [59, 55, 60, 67],
            ])),
            ExpectedViolation::Leap,
        ),
        (
            "preparation",
            fux.check(&voices(&[[48, 50, 60, 67]])),
            ExpectedViolation::Preparation,
        ),
        (
            "global displacement",
            chorale.check(&voices(&[[48, 55, 60, 67], [55, 62, 67, 74]])),
            ExpectedViolation::Displacement,
        ),
    ];

    for (name, violations, expected) in fixtures {
        assert!(
            violations
                .iter()
                .any(|violation| expected.matches(&violation.kind)),
            "{name} fixture did not produce its typed violation: {violations:#?}"
        );
    }
}

fn context() -> MusicalContext {
    let theory = TheoryRef::new("neume.counterpoint.theory", "1").expect("theory is valid");
    let model = ModelRef::new(
        &theory,
        "neume.counterpoint.model.satb",
        "1",
        ModelContextRequirements::new(),
    )
    .expect("model is valid");
    MusicalContext::builder(
        theory,
        model,
        TemporalContext::Free,
        DeterministicSeedPath::root(611),
    )
    .with_ensemble(
        EnsembleCapabilities::new()
            .with_max_simultaneous_entities(4)
            .expect("polyphony is valid"),
    )
    .build()
    .expect("context is valid")
}

fn provenance(operation: &str) -> StructuralProvenance {
    StructuralProvenance::new(
        PackageRef::new("org.neume.traditions.counterpoint", "1.0.0").expect("package is valid"),
        StructuralOperation::new(operation).expect("operation is valid"),
        [ProvenanceSource::whole(
            SourceReference::new("counterpoint_realization_test").expect("source is valid"),
        )],
        ExtensionPayload::new(),
    )
    .expect("provenance is valid")
}

fn request(
    context: &MusicalContext,
    position: usize,
    policy: RealizationPolicy,
    anchors: impl FnOnce(EntityId) -> Vec<RealizationAnchor>,
) -> RealizationRequest {
    let entity = Entity::new(
        context,
        EntityKey::new(format!("harmony.{position}")).expect("entity key is valid"),
        EntityKind::new("neume.genres.counterpoint.harmony").expect("entity kind is valid"),
        ExtensionPayload::new(),
    );
    let entity_id = entity.id();
    let mut builder = MusicalDiagram::builder(context);
    builder.add_entity(entity).expect("entity inserts");
    let diagram = builder.build().expect("diagram builds");
    let region = MusicalRegion::new(
        &diagram,
        RegionSupport::Interval(FiniteInterval::new(0, 480).expect("interval is valid")),
        [entity_id],
        [],
    )
    .expect("region is valid");
    let analysis = Analysis::new(
        context,
        &region,
        AnalysisSpec::new(
            AnalysisFrameRef::new("neume.counterpoint.frame", "1").expect("frame is valid"),
            AnalysisKind::new("neume.counterpoint.realization").expect("kind is valid"),
            ExtensionPayload::new(),
            AnalysisProvenance::new(
                AnalysisMethod::new("neume.counterpoint.authored").expect("method is valid"),
                PackageRef::new("org.neume.traditions.counterpoint", "1.0.0")
                    .expect("package is valid"),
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
            RealizationKind::new("neume.counterpoint.satb").expect("kind is valid"),
            ExtensionPayload::new(),
        )
        .expect("analysis selects");
    let sort = TransformSort::atom(TransformSortRef::new(
        PackageRef::new("org.neume.traditions.counterpoint", "1.0.0").expect("package is valid"),
        context.model(),
        TransformSortName::new("harmony").expect("sort is valid"),
    ));
    let transform = TransformTerm::primitive(
        TransformSignature::new(sort.clone(), sort, TransformClass::TotalDeterministicPure),
        TransformName::new("neume.counterpoint.realize.satb").expect("name is valid"),
        ExtensionPayload::new(),
        None,
    )
    .expect("term is valid");
    RealizationRequest::new(
        selected,
        RealizationRequestSpec::new(
            diagram,
            context.model().clone(),
            context.ensemble().clone(),
            transform,
            policy,
            DeterministicSeedPath::root(700 + u64::try_from(position).expect("position fits")),
            provenance("counterpoint.request"),
        )
        .with_anchors(anchors(entity_id)),
    )
    .expect("request is valid")
}

fn narrow_ranges() -> SatbRanges {
    SatbRanges {
        bass: VoiceRange::new(48, 48).expect("range is valid"),
        tenor: VoiceRange::new(55, 60).expect("range is valid"),
        alto: VoiceRange::new(55, 60).expect("range is valid"),
        soprano: VoiceRange::new(64, 67).expect("range is valid"),
    }
}

#[test]
fn prescribed_and_inferable_harmony_use_anchors_global_search_and_materialization() {
    let context = context();
    let spec = CounterpointSpec::chorale(narrow_ranges())
        .with_inference_palette([0, 4, 5, 7])
        .expect("palette is valid")
        .with_anchor(ManualVoiceAnchor::new(0, SatbVoice::Bass, 48))
        .with_anchor(ManualVoiceAnchor::new(0, SatbVoice::Tenor, 55))
        .with_anchor(ManualVoiceAnchor::new(0, SatbVoice::Alto, 60))
        .with_anchor(ManualVoiceAnchor::new(0, SatbVoice::Soprano, 64))
        .with_anchor(ManualVoiceAnchor::new(1, SatbVoice::Bass, 48));
    let bass_anchor = spec.anchors[0];
    let plan = CounterpointPlan::new(
        vec![
            CounterpointHarmony::prescribed([0, 4, 7]).expect("harmony is valid"),
            CounterpointHarmony::inferable(),
        ],
        spec,
    )
    .expect("plan is valid")
    .with_maximum_candidates(32)
    .expect("bound is valid");
    assert_eq!(plan.candidates(0).expect("candidates enumerate").len(), 1);
    assert_eq!(plan.candidates(1).expect("candidates enumerate").len(), 12);

    let policy = plan.realization_policy().expect("policy builds");
    let requests = (0..2)
        .map(|position| {
            request(&context, position, policy.clone(), |abstract_entity| {
                if position == 0 {
                    vec![
                        bass_anchor
                            .realization_anchor(&context, abstract_entity)
                            .expect("anchor adapts"),
                    ]
                } else {
                    Vec::new()
                }
            })
        })
        .collect::<Vec<_>>();
    let mut generators = CandidateGeneratorRegistry::new();
    let mut hard = HardConstraintRegistry::new();
    let mut soft = SoftPolicyRegistry::new();
    plan.register_with(context, &mut generators, &mut hard, &mut soft)
        .expect("plan registers");
    let search = RealizationEngine::new(generators, hard, soft)
        .realize(&requests)
        .expect("global path is realizable");

    assert_eq!(search.selected().len(), 2);
    assert_eq!(
        counterpoint_candidate_notes(search.selected()[0].candidate()).expect("notes decode"),
        [48, 55, 60, 64]
    );
    assert_eq!(
        counterpoint_candidate_notes(search.selected()[1].candidate()).expect("notes decode"),
        [48, 55, 60, 64],
        "exact global motion must retain the soprano when all options are feasible"
    );
    assert_eq!(
        counterpoint_candidate_harmony(search.selected()[1].candidate()).expect("harmony decodes"),
        BTreeSet::from([0, 4, 7])
    );
    assert_eq!(
        counterpoint_candidate_history(search.selected()[1].candidate()).expect("history decodes"),
        vec![[48, 55, 60, 64], [48, 55, 60, 64]]
    );
    assert_eq!(search.transitions().len(), 1);
    assert_eq!(search.transitions()[0].correspondence().branches().len(), 4);
    assert_eq!(search.transitions()[0].cardinality_events().len(), 4);
    assert!(search.summary().generated_candidates > search.selected().len());
    assert!(
        search.summary().rejected_candidates > 0,
        "crossed structural-voice candidates must be rejected by the adapted checker"
    );
    assert!(search.summary().evaluated_transitions > 0);
    assert!(
        search
            .named_costs()
            .iter()
            .any(|cost| cost.policy().as_str() == "neume.genres.counterpoint.policy.global_motion")
    );

    let result = search
        .finalize(1, &requests[1])
        .expect("selection finalizes");
    let mut materializers = MaterializationRegistry::new();
    materializers
        .register(CounterpointMaterializer::new(480, 90).expect("materializer is valid"))
        .expect("materializer registers");
    let materialized = materializers
        .materialize(
            &MaterializerName::new("neume.genres.counterpoint.materializer.midi")
                .expect("name is valid"),
            &result,
        )
        .expect("SATB frame materializes");
    let playback = materialized.for_use(MaterializationUse::Playback);
    assert_eq!(playback.pattern().len(), 4);
    assert_eq!(playback.provenance().len(), 4);
    assert_eq!(
        playback
            .pattern()
            .events()
            .iter()
            .map(MidiEvent::channel)
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([0, 1, 2, 3])
    );
}
