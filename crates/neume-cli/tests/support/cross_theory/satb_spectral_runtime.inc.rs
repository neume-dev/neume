use neume_cat::instances::free_abelian::FreeAbelian;
use neume_core::MidiEvent;
use neume_genres::{
    CounterpointHarmony, CounterpointMaterializer, CounterpointPlan, CounterpointSpec,
    ManualVoiceAnchor, SatbRanges, SatbVoice, VoiceRange,
};
use neume_output::write_midi;
use neume_realize::{
    CandidateGeneratorRegistry, HardConstraintRegistry, MaterializationRegistry,
    MaterializationUse, MaterializerName, RealizationAnchor, RealizationEngine, RealizationPolicy,
    RealizationRequest, RealizationRequestSpec, SoftPolicyRegistry, StructuralOperation,
    StructuralProvenance,
};
use neume_spectral::{
    LatticeSonority, MIDI_PROFILE_NAME, MidiApproximationMaterializer, PrimeBasis, RetuningPoint,
    RetuningTrajectory, SpectralRealizationPlan, midi_instrument_profile,
    spectral_candidate_target,
};
use neume_structure::{
    Analysis, AnalysisAuthority, AnalysisFrameRef, AnalysisKind, AnalysisMethod, AnalysisOverlay,
    AnalysisProvenance, AnalysisSpec, AnalysisStatus, CapabilityName, DeterministicSeedPath,
    EnsembleCapabilities, Entity, EntityId, EntityKey, EntityKind, ExtensionPayload,
    FiniteInterval, ModelContextRequirements, ModelRef, MusicalContext, MusicalDiagram,
    MusicalRegion, PackageRef, ProvenanceSource, RealizationKind, RegionSupport, SourceReference,
    TemporalContext, TheoryRef, TuningRatio,
};
use neume_transform::{
    TransformClass, TransformName, TransformSignature, TransformSort, TransformSortName,
    TransformSortRef, TransformTerm,
};

pub(super) struct RuntimeEvidence {
    pub rendered_events: usize,
    pub inspection: String,
}

pub(super) fn run_satb() -> RuntimeEvidence {
    let context = counterpoint_context();
    let anchors = [
        ManualVoiceAnchor::new(0, SatbVoice::Bass, 48),
        ManualVoiceAnchor::new(0, SatbVoice::Tenor, 55),
        ManualVoiceAnchor::new(0, SatbVoice::Alto, 60),
        ManualVoiceAnchor::new(0, SatbVoice::Soprano, 64),
    ];
    let spec = CounterpointSpec::chorale(SatbRanges {
        bass: VoiceRange::new(48, 48).expect("range is valid"),
        tenor: VoiceRange::new(55, 55).expect("range is valid"),
        alto: VoiceRange::new(60, 60).expect("range is valid"),
        soprano: VoiceRange::new(64, 64).expect("range is valid"),
    });
    let plan = anchors
        .into_iter()
        .fold(spec, CounterpointSpec::with_anchor);
    let plan = CounterpointPlan::new(
        vec![CounterpointHarmony::prescribed([0, 4, 7]).expect("harmony is valid")],
        plan,
    )
    .expect("counterpoint plan is valid")
    .with_maximum_candidates(8)
    .expect("candidate bound is valid");
    let policy = plan.realization_policy().expect("policy builds");
    let request = realization_request(
        &context,
        "org.neume.traditions.counterpoint",
        "neume.counterpoint",
        "satb",
        policy,
        plan.spec()
            .anchors
            .iter()
            .map(|anchor| {
                anchor
                    .realization_anchor(
                        &context,
                        abstract_entity_for(
                            &context,
                            "org.neume.traditions.counterpoint",
                            "neume.counterpoint",
                        ),
                    )
                    .expect("manual SATB anchor adapts")
            })
            .collect(),
    );
    let mut generators = CandidateGeneratorRegistry::new();
    let mut hard = HardConstraintRegistry::new();
    let mut soft = SoftPolicyRegistry::new();
    plan.register_with(context, &mut generators, &mut hard, &mut soft)
        .expect("counterpoint runtime registers");
    let search = RealizationEngine::new(generators, hard, soft)
        .realize(std::slice::from_ref(&request))
        .expect("SATB frame realizes");
    let candidate_inspection = neume_cli::inspect::render_candidate(
        search.selected()[0].candidate(),
        neume_cli::inspect::InspectDetail::Expanded,
    );
    let result = search.finalize(0, &request).expect("SATB result finalizes");
    let provenance_inspection = neume_cli::inspect::render_provenance(
        &result,
        None,
        neume_cli::inspect::InspectDetail::Concise,
    )
    .expect("SATB provenance inspects");
    let mut materializers = MaterializationRegistry::new();
    materializers
        .register(CounterpointMaterializer::new(480, 90).expect("materializer is valid"))
        .expect("counterpoint materializer registers");
    let materialized = materializers
        .materialize(
            &MaterializerName::new("neume.genres.counterpoint.materializer.midi")
                .expect("name is valid"),
            &result,
        )
        .expect("SATB result materializes");
    let playback = materialized.for_use(MaterializationUse::Playback);
    render(playback.pattern(), "satb");
    RuntimeEvidence {
        rendered_events: playback.pattern().len(),
        inspection: format!("{candidate_inspection}{provenance_inspection}"),
    }
}

pub(super) fn run_spectral() -> RuntimeEvidence {
    let plan = spectral_plan();
    let context = spectral_context();
    let request = realization_request(
        &context,
        "org.neume.ratio-spectral",
        "neume.spectral",
        "target",
        plan.realization_policy().expect("spectral policy builds"),
        Vec::new(),
    );
    let mut generators = CandidateGeneratorRegistry::new();
    plan.register_with(context, &mut generators)
        .expect("spectral runtime registers");
    let search = RealizationEngine::new(
        generators,
        HardConstraintRegistry::new(),
        SoftPolicyRegistry::new(),
    )
    .realize(std::slice::from_ref(&request))
    .expect("MIDI-compatible spectral target realizes");
    assert_eq!(
        spectral_candidate_target(search.selected()[0].candidate()).expect("target decodes"),
        "midi_12edo_approximation"
    );
    let selected_inspection = neume_cli::inspect::render_selected_path(
        &search,
        neume_cli::inspect::InspectDetail::Expanded,
    );
    let result = search
        .finalize(0, &request)
        .expect("spectral result finalizes");
    let provenance_inspection = neume_cli::inspect::render_provenance(
        &result,
        None,
        neume_cli::inspect::InspectDetail::Concise,
    )
    .expect("spectral provenance inspects");
    let mut materializers = MaterializationRegistry::<MidiEvent>::new();
    materializers
        .register(MidiApproximationMaterializer::new(960, 88).expect("materializer is valid"))
        .expect("spectral materializer registers");
    let materialized = materializers
        .materialize(
            &MaterializerName::new("neume.spectral.materializer.midi").expect("name is valid"),
            &result,
        )
        .expect("spectral result materializes");
    let playback = materialized.for_use(MaterializationUse::Playback);
    render(playback.pattern(), "spectral");
    RuntimeEvidence {
        rendered_events: playback.pattern().len(),
        inspection: format!("{selected_inspection}{provenance_inspection}"),
    }
}

fn ratio(numerator: u64, denominator: u64) -> TuningRatio {
    TuningRatio::new(numerator, denominator).expect("ratio is valid")
}

fn spectral_plan() -> SpectralRealizationPlan {
    let lattice = LatticeSonority::new(
        PrimeBasis::<3>::five_limit(),
        [
            FreeAbelian::from_coords([0, 0, 0]),
            FreeAbelian::from_coords([-2, 0, 1]),
            FreeAbelian::from_coords([-1, 1, 0]),
        ],
    )
    .expect("lattice is valid");
    let origin = lattice.realize().expect("lattice realizes");
    let retuned =
        RetuningPoint::new(480, [ratio(1, 1), ratio(6, 5), ratio(3, 2)]).expect("retuning");
    let trajectory = RetuningTrajectory::new([RetuningPoint::from_sonority(0, &origin), retuned])
        .expect("trajectory is valid");
    SpectralRealizationPlan::new(origin, 69)
        .with_retuning(trajectory)
        .expect("trajectory starts at source")
}

fn counterpoint_context() -> MusicalContext {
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
    .expect("counterpoint context is valid")
}

fn spectral_context() -> MusicalContext {
    let theory = TheoryRef::new("neume.spectral.theory", "1").expect("theory is valid");
    let model = ModelRef::new(
        &theory,
        "neume.spectral.model.midi",
        "1",
        ModelContextRequirements::new(),
    )
    .expect("model is valid");
    MusicalContext::builder(
        theory,
        model,
        TemporalContext::Free,
        DeterministicSeedPath::root(802),
    )
    .with_ensemble(
        EnsembleCapabilities::new()
            .with_max_simultaneous_entities(3)
            .expect("polyphony is valid")
            .with_instrument_profile(
                CapabilityName::new(MIDI_PROFILE_NAME).expect("profile name is valid"),
                midi_instrument_profile(3).expect("profile is valid"),
            )
            .expect("profile registers"),
    )
    .build()
    .expect("spectral context is valid")
}

fn abstract_entity_for(context: &MusicalContext, package: &str, namespace: &str) -> EntityId {
    let entity = Entity::new(
        context,
        EntityKey::new(format!("{namespace}.source")).expect("entity key is valid"),
        EntityKind::new(format!("{namespace}.source")).expect("entity kind is valid"),
        ExtensionPayload::new(),
    );
    let id = entity.id();
    let _ = package;
    id
}

fn realization_request(
    context: &MusicalContext,
    package: &str,
    namespace: &str,
    target: &str,
    policy: RealizationPolicy,
    anchors: Vec<RealizationAnchor>,
) -> RealizationRequest {
    let entity = Entity::new(
        context,
        EntityKey::new(format!("{namespace}.source")).expect("entity key is valid"),
        EntityKind::new(format!("{namespace}.source")).expect("entity kind is valid"),
        ExtensionPayload::new(),
    );
    let entity_id = entity.id();
    assert!(
        anchors
            .iter()
            .all(|anchor| anchor.abstract_entity() == entity_id),
        "anchors must address the request's deterministic abstract entity"
    );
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
    let package_ref = PackageRef::new(package, "1.0.0").expect("package is valid");
    let analysis = Analysis::new(
        context,
        &region,
        AnalysisSpec::new(
            AnalysisFrameRef::new(format!("{namespace}.frame"), "1").expect("frame is valid"),
            AnalysisKind::new(format!("{namespace}.realization")).expect("kind is valid"),
            ExtensionPayload::new(),
            AnalysisProvenance::new(
                AnalysisMethod::new(format!("{namespace}.authored")).expect("method is valid"),
                package_ref.clone(),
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
            RealizationKind::new(format!("{namespace}.{target}")).expect("kind is valid"),
            ExtensionPayload::new(),
        )
        .expect("analysis selects");
    let sort = TransformSort::atom(TransformSortRef::new(
        package_ref.clone(),
        context.model(),
        TransformSortName::new("material").expect("sort is valid"),
    ));
    let transform = TransformTerm::primitive(
        TransformSignature::new(sort.clone(), sort, TransformClass::TotalDeterministicPure),
        TransformName::new(format!("{namespace}.realize")).expect("name is valid"),
        ExtensionPayload::new(),
        None,
    )
    .expect("term is valid");
    let provenance = StructuralProvenance::new(
        package_ref,
        StructuralOperation::new(format!("{namespace}.request")).expect("operation is valid"),
        [ProvenanceSource::whole(
            SourceReference::new("cross_theory_acceptance").expect("source is valid"),
        )],
        ExtensionPayload::new(),
    )
    .expect("provenance is valid");
    RealizationRequest::new(
        selected,
        RealizationRequestSpec::new(
            diagram,
            context.model().clone(),
            context.ensemble().clone(),
            transform,
            policy,
            DeterministicSeedPath::root(810),
            provenance,
        )
        .with_anchors(anchors),
    )
    .expect("request is valid")
}

fn render(pattern: &neume_core::Pattern<MidiEvent>, stem: &str) {
    let directory = tempfile::tempdir().expect("temporary render directory");
    let path = directory.path().join(format!("{stem}.mid"));
    write_midi(pattern, &path, 120.0, 480, stem, &[], None).expect("MIDI renders");
    assert!(std::fs::metadata(path).expect("rendered file exists").len() > 0);
}
