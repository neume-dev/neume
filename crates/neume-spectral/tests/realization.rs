#![allow(missing_docs)]

use neume_cat::instances::free_abelian::FreeAbelian;
use neume_core::{Event, MidiEvent};
use neume_realize::{
    CandidateGeneratorRegistry, HardConstraintRegistry, MaterializationRegistry,
    MaterializationUse, MaterializerName, RealizationEngine, RealizationRequest,
    RealizationRequestSpec, SoftPolicyRegistry, StructuralOperation, StructuralProvenance,
};
use neume_spectral::{
    EXACT_PROFILE_NAME, LatticeSonority, MIDI_PROFILE_NAME, MidiApproximationMaterializer,
    PrimeBasis, RatioEvent, RatioMaterializer, RatioSonority, RetuningPoint, RetuningTrajectory,
    SpectralModelError, SpectralRealizationPlan, exact_instrument_profile, midi_instrument_profile,
    spectral_candidate_approximations, spectral_candidate_ratios, spectral_candidate_target,
};
use neume_structure::{
    Analysis, AnalysisAuthority, AnalysisFrameRef, AnalysisKind, AnalysisMethod, AnalysisOverlay,
    AnalysisProvenance, AnalysisSpec, AnalysisStatus, CapabilityName, DeterministicSeedPath,
    EnsembleCapabilities, Entity, EntityKey, EntityKind, ExtensionPayload, FiniteInterval,
    ModelContextRequirements, ModelRef, MusicalContext, MusicalDiagram, MusicalRegion, PackageRef,
    ProvenanceSource, RealizationKind, RegionSupport, SourceReference, TemporalContext, TheoryRef,
    TuningRatio,
};
use neume_transform::{
    TransformClass, TransformName, TransformSignature, TransformSort, TransformSortName,
    TransformSortRef, TransformTerm,
};

fn ratio(numerator: u64, denominator: u64) -> TuningRatio {
    TuningRatio::new(numerator, denominator).expect("ratio is valid")
}

fn source_plan() -> SpectralRealizationPlan {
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
    let retuned = RetuningPoint::new(480, [ratio(1, 1), ratio(6, 5), ratio(3, 2)])
        .expect("retuning point is valid");
    let trajectory = RetuningTrajectory::new([RetuningPoint::from_sonority(0, &origin), retuned])
        .expect("trajectory is valid");
    SpectralRealizationPlan::new(origin, 69)
        .with_retuning(trajectory)
        .expect("trajectory starts at source")
}

fn context(exact: bool) -> MusicalContext {
    let suffix = if exact { "exact" } else { "midi" };
    let theory = TheoryRef::new("neume.spectral.theory", "1").expect("theory is valid");
    let model = ModelRef::new(
        &theory,
        format!("neume.spectral.model.{suffix}"),
        "1",
        ModelContextRequirements::new(),
    )
    .expect("model is valid");
    let profile = if exact {
        exact_instrument_profile(3, true).expect("profile is valid")
    } else {
        midi_instrument_profile(3).expect("profile is valid")
    };
    let profile_name = if exact {
        EXACT_PROFILE_NAME
    } else {
        MIDI_PROFILE_NAME
    };
    MusicalContext::builder(
        theory,
        model,
        TemporalContext::Free,
        DeterministicSeedPath::root(if exact { 801 } else { 802 }),
    )
    .with_ensemble(
        EnsembleCapabilities::new()
            .with_max_simultaneous_entities(3)
            .expect("polyphony is valid")
            .with_instrument_profile(
                CapabilityName::new(profile_name).expect("profile name is valid"),
                profile,
            )
            .expect("profile registers"),
    )
    .build()
    .expect("context is valid")
}

fn provenance(operation: &str) -> StructuralProvenance {
    StructuralProvenance::new(
        PackageRef::new("org.neume.ratio-spectral", "1.0.0").expect("package is valid"),
        StructuralOperation::new(operation).expect("operation is valid"),
        [ProvenanceSource::whole(
            SourceReference::new("spectral_realization_test").expect("source is valid"),
        )],
        ExtensionPayload::new(),
    )
    .expect("provenance is valid")
}

fn request(context: &MusicalContext, plan: &SpectralRealizationPlan) -> RealizationRequest {
    let entity = Entity::new(
        context,
        EntityKey::new("spectral.source").expect("entity key is valid"),
        EntityKind::new("neume.spectral.ratio_sonority").expect("entity kind is valid"),
        ExtensionPayload::new(),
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
            AnalysisFrameRef::new("neume.spectral.frame", "1").expect("frame is valid"),
            AnalysisKind::new("neume.spectral.realization").expect("kind is valid"),
            ExtensionPayload::new(),
            AnalysisProvenance::new(
                AnalysisMethod::new("neume.spectral.authored").expect("method is valid"),
                PackageRef::new("org.neume.ratio-spectral", "1.0.0").expect("package is valid"),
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
            RealizationKind::new("neume.spectral.target").expect("kind is valid"),
            ExtensionPayload::new(),
        )
        .expect("analysis selects");
    let sort = TransformSort::atom(TransformSortRef::new(
        PackageRef::new("org.neume.ratio-spectral", "1.0.0").expect("package is valid"),
        context.model(),
        TransformSortName::new("ratio_sonority").expect("sort is valid"),
    ));
    let transform = TransformTerm::primitive(
        TransformSignature::new(sort.clone(), sort, TransformClass::TotalDeterministicPure),
        TransformName::new("neume.spectral.realize").expect("name is valid"),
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
            plan.realization_policy().expect("policy builds"),
            DeterministicSeedPath::root(810),
            provenance("spectral.request"),
        ),
    )
    .expect("request is valid")
}

fn realize(
    context: MusicalContext,
    plan: &SpectralRealizationPlan,
) -> (RealizationRequest, neume_realize::RealizationSearchResult) {
    let request = request(&context, plan);
    let mut generators = CandidateGeneratorRegistry::new();
    plan.register_with(context, &mut generators)
        .expect("generator registers");
    let search = RealizationEngine::new(
        generators,
        HardConstraintRegistry::new(),
        SoftPolicyRegistry::new(),
    )
    .realize(std::slice::from_ref(&request))
    .expect("one capability-compatible target remains");
    (request, search)
}

#[test]
fn capabilities_choose_different_explicit_exact_and_midi_results() {
    let plan = source_plan();
    let (exact_request, exact_search) = realize(context(true), &plan);
    let (midi_request, midi_search) = realize(context(false), &plan);
    let exact_candidate = exact_search.selected()[0].candidate();
    let midi_candidate = midi_search.selected()[0].candidate();

    assert_eq!(
        spectral_candidate_target(exact_candidate).expect("target decodes"),
        "exact_ratio"
    );
    assert_eq!(
        spectral_candidate_target(midi_candidate).expect("target decodes"),
        "midi_12edo_approximation"
    );
    assert_eq!(
        spectral_candidate_ratios(exact_candidate).expect("ratios decode"),
        vec![ratio(1, 1), ratio(5, 4), ratio(3, 2)]
    );
    assert_eq!(
        spectral_candidate_ratios(midi_candidate).expect("ratios decode"),
        vec![ratio(1, 1), ratio(5, 4), ratio(3, 2)]
    );
    let approximations = spectral_candidate_approximations(midi_candidate).expect("reports decode");
    assert_eq!(
        approximations
            .iter()
            .map(|report| report.midi_note)
            .collect::<Vec<_>>(),
        vec![69, 73, 76]
    );
    assert_eq!(approximations[1].signed_error_millicents, 13_686);
    assert_eq!(approximations[2].signed_error_millicents, -1_955);
    assert_eq!(exact_search.summary().rejected_candidates, 1);
    assert_eq!(midi_search.summary().rejected_candidates, 1);
    assert_ne!(
        exact_candidate.concrete().id(),
        midi_candidate.concrete().id()
    );

    let exact_result = exact_search
        .finalize(0, &exact_request)
        .expect("exact selection finalizes");
    let mut ratio_materializers = MaterializationRegistry::<RatioEvent>::new();
    ratio_materializers
        .register(RatioMaterializer::from_plan(960, &plan).expect("materializer is valid"))
        .expect("materializer registers");
    let exact_plan = ratio_materializers
        .materialize(
            &MaterializerName::new("neume.spectral.materializer.ratio").expect("name is valid"),
            &exact_result,
        )
        .expect("exact ratios materialize");
    let exact_output = exact_plan.for_use(MaterializationUse::Playback);
    assert_eq!(exact_output.pattern().len(), 3);
    assert_eq!(exact_output.controls().len(), 3);
    assert_eq!(exact_output.provenance().len(), 6);
    assert_eq!(
        exact_output
            .pattern()
            .events()
            .iter()
            .map(|event| event.frequency_ratio())
            .collect::<Vec<_>>(),
        vec![ratio(1, 1), ratio(5, 4), ratio(3, 2)]
    );
    assert!(
        exact_output
            .controls()
            .iter()
            .all(|control| control.points().len() == 2)
    );

    let midi_result = midi_search
        .finalize(0, &midi_request)
        .expect("MIDI selection finalizes");
    let mut midi_materializers = MaterializationRegistry::<MidiEvent>::new();
    midi_materializers
        .register(MidiApproximationMaterializer::new(960, 88).expect("materializer is valid"))
        .expect("materializer registers");
    let midi_plan = midi_materializers
        .materialize(
            &MaterializerName::new("neume.spectral.materializer.midi").expect("name is valid"),
            &midi_result,
        )
        .expect("MIDI approximation materializes");
    let midi_output = midi_plan.for_use(MaterializationUse::Playback);
    assert_eq!(midi_output.controls().len(), 0);
    assert_eq!(midi_output.provenance().len(), 3);
    assert_eq!(
        midi_output
            .pattern()
            .events()
            .iter()
            .map(MidiEvent::pitch)
            .collect::<Vec<_>>(),
        vec![69, 73, 76]
    );
}

#[test]
fn ratio_events_shift_without_any_pitch_class_or_midi_conversion() {
    let event = RatioEvent::new(0, 480, ratio(7, 4), ratio(1, 7), 0).expect("event is valid");
    assert_eq!(event.frequency_ratio(), ratio(7, 4));
    assert_eq!(event.shift(120).start_tick(), 120);
    assert_eq!(event.with_timing(240, 960).duration_ticks(), 960);
}

#[test]
fn trajectory_and_limited_target_failures_are_typed() {
    let one = RatioSonority::new([ratio(1, 1)]).expect("sonority is valid");
    assert_eq!(
        RetuningTrajectory::new(Vec::new()),
        Err(SpectralModelError::EmptyTrajectory)
    );
    assert_eq!(
        RetuningTrajectory::new([
            RetuningPoint::from_sonority(480, &one),
            RetuningPoint::from_sonority(480, &one),
        ]),
        Err(SpectralModelError::NonMonotoneTrajectory)
    );
    let outside = SpectralRealizationPlan::new(
        RatioSonority::new([ratio(2, 1)]).expect("sonority is valid"),
        127,
    );
    assert!(matches!(
        outside.approximations(),
        Err(SpectralModelError::ApproximationOutsideMidi {
            numerator: 2,
            denominator: 1,
            reference: 127,
        })
    ));
    let (request, search) = realize(context(true), &outside);
    assert_eq!(search.summary().generated_candidates, 1);
    assert_eq!(
        spectral_candidate_target(search.selected()[0].candidate()).expect("target decodes"),
        "exact_ratio"
    );
    search
        .finalize(0, &request)
        .expect("exact target remains realizable outside MIDI");
}
