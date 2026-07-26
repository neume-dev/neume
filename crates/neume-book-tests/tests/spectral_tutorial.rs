//! Executable contracts for the exact-ratio/spectral mdBook tutorial.

use std::f64::consts::TAU;
use std::path::{Path, PathBuf};

use neume_cat::instances::free_abelian::FreeAbelian;
use neume_core::{MidiEvent, Pattern};
use neume_output::write_midi;
use neume_realize::{
    CandidateGeneratorRegistry, ControlSignal, HardConstraintRegistry, MaterializationPlan,
    MaterializationRegistry, MaterializerName, RealizationEngine, RealizationRequest,
    RealizationRequestSpec, SoftPolicyRegistry, StructuralOperation, StructuralProvenance,
};
use neume_spectral::{
    EXACT_PROFILE_NAME, LatticeSonority, MIDI_PROFILE_NAME, MidiApproximationMaterializer,
    PartialSpectrum, PrimeBasis, RatioEvent, RatioMaterializer, RetuningPoint, RetuningTrajectory,
    SpectralPartial, SpectralRealizationPlan, exact_instrument_profile, midi_instrument_profile,
    spectral_candidate_approximations, spectral_candidate_ratios, spectral_candidate_target,
};
use neume_structure::{
    Analysis, AnalysisAuthority, AnalysisFrameRef, AnalysisKind, AnalysisMethod, AnalysisOverlay,
    AnalysisProvenance, AnalysisSpec, AnalysisStatus, CapabilityName, DeterministicSeedPath,
    EnsembleCapabilities, Entity, EntityKey, EntityKind, ExtensionKey, ExtensionPayload,
    ExtensionValue, FiniteInterval, ModelContextRequirements, ModelRef, MusicalContext,
    MusicalDiagram, MusicalRegion, PackageRef, ProvenanceSource, RealizationKind, RegionSupport,
    SourceReference, TemporalContext, TheoryRef, TuningRatio,
};
use neume_transform::{
    TransformClass, TransformName, TransformSignature, TransformSort, TransformSortName,
    TransformSortRef, TransformTerm,
};

const PPQ: i64 = 480;
const BPM: f64 = 60.0;
const DURATION_TICKS: i64 = 15_360;
const SAMPLE_RATE: u32 = 48_000;
const SPECTRAL_ANCHORS: &[&str] = &[
    "spectral_material",
    "spectral_trajectory",
    "spectral_targets",
    "spectral_render",
];

fn ratio(numerator: u64, denominator: u64) -> TuningRatio {
    TuningRatio::new(numerator, denominator).expect("tutorial ratio is positive")
}

// ANCHOR: spectral_material
fn spectral_material() -> (PartialSpectrum, LatticeSonority<4>) {
    // An indexed harmonic spectrum keeps partial number and amplitude.
    let spectrum = PartialSpectrum::new([
        SpectralPartial::harmonic(1, ratio(1, 1)).unwrap(),
        SpectralPartial::harmonic(2, ratio(3, 5)).unwrap(),
        SpectralPartial::harmonic(3, ratio(1, 2)).unwrap(),
        SpectralPartial::harmonic(5, ratio(2, 5)).unwrap(),
        SpectralPartial::harmonic(7, ratio(1, 4)).unwrap(),
        SpectralPartial::harmonic(9, ratio(1, 5)).unwrap(),
    ])
    .unwrap();

    // A prime lattice is a different structural view: coordinates are
    // authored intervals, not measured partial indices.
    let lattice = LatticeSonority::new(
        PrimeBasis::new([2, 3, 5, 7]).unwrap(),
        [
            FreeAbelian::from_coords([0, 0, 0, 0]),  // 1/1
            FreeAbelian::from_coords([-2, 0, 1, 0]), // 5/4
            FreeAbelian::from_coords([-1, 1, 0, 0]), // 3/2
            FreeAbelian::from_coords([-2, 0, 0, 1]), // 7/4
            FreeAbelian::from_coords([1, 0, 0, 0]),  // 2/1
            FreeAbelian::from_coords([-1, 0, 1, 0]), // 5/2
        ],
    )
    .unwrap();

    assert_eq!(spectrum.partials()[4].frequency_ratio(), ratio(7, 1));
    assert_eq!(
        lattice.realize().unwrap().ratios(),
        &[
            ratio(1, 1),
            ratio(5, 4),
            ratio(3, 2),
            ratio(7, 4),
            ratio(2, 1),
            ratio(5, 2)
        ]
    );
    (spectrum, lattice)
}
// ANCHOR_END: spectral_material

// ANCHOR: spectral_trajectory
fn spectral_plan() -> SpectralRealizationPlan {
    let (spectrum, lattice) = spectral_material();
    let origin = spectrum.ratio_sonority().unwrap();
    let compressed = lattice.realize().unwrap();

    // Six persistent entities move from a harmonic spectrum, through a
    // rationally perturbed field and a compressed 7-limit lattice, then home.
    let trajectory = RetuningTrajectory::new([
        RetuningPoint::from_sonority(0, &origin),
        RetuningPoint::new(
            3_840,
            [
                ratio(1, 1),
                ratio(63, 32),
                ratio(23, 8),
                ratio(79, 16),
                ratio(113, 16),
                ratio(145, 16),
            ],
        )
        .unwrap(),
        RetuningPoint::from_sonority(7_680, &compressed),
        RetuningPoint::new(
            11_520,
            [
                ratio(1, 1),
                ratio(2, 1),
                ratio(13, 4),
                ratio(21, 4),
                ratio(29, 4),
                ratio(37, 4),
            ],
        )
        .unwrap(),
        RetuningPoint::from_sonority(15_360, &origin),
    ])
    .unwrap();

    SpectralRealizationPlan::from_spectrum(&spectrum, 33)
        .unwrap()
        .with_retuning(trajectory)
        .unwrap()
}
// ANCHOR_END: spectral_trajectory

fn context(exact: bool, polyphony: u32) -> MusicalContext {
    let suffix = if exact { "exact" } else { "midi" };
    let theory = TheoryRef::new("neume.spectral.tutorial", "1").unwrap();
    let model = ModelRef::new(
        &theory,
        format!("neume.spectral.tutorial.{suffix}"),
        "1",
        ModelContextRequirements::new(),
    )
    .unwrap();
    let (profile_name, profile) = if exact {
        (
            EXACT_PROFILE_NAME,
            exact_instrument_profile(polyphony, true).unwrap(),
        )
    } else {
        (
            MIDI_PROFILE_NAME,
            midi_instrument_profile(polyphony).unwrap(),
        )
    };
    MusicalContext::builder(
        theory,
        model,
        TemporalContext::Free,
        DeterministicSeedPath::root(if exact { 1_401 } else { 1_402 }),
    )
    .with_ensemble(
        EnsembleCapabilities::new()
            .with_max_simultaneous_entities(polyphony)
            .unwrap()
            .with_instrument_profile(CapabilityName::new(profile_name).unwrap(), profile)
            .unwrap(),
    )
    .build()
    .unwrap()
}

fn provenance(operation: &str) -> StructuralProvenance {
    StructuralProvenance::new(
        PackageRef::new("org.neume.ratio-spectral", "1.0.0").unwrap(),
        StructuralOperation::new(operation).unwrap(),
        [ProvenanceSource::whole(
            SourceReference::new("book.spectral.listening-study").unwrap(),
        )],
        ExtensionPayload::new(),
    )
    .unwrap()
}

fn request(context: &MusicalContext, plan: &SpectralRealizationPlan) -> RealizationRequest {
    let entity = Entity::new(
        context,
        EntityKey::new("spectral.study.source").unwrap(),
        EntityKind::new("neume.spectral.ratio_sonority").unwrap(),
        ExtensionPayload::new(),
    );
    let entity_id = entity.id();
    let mut diagram = MusicalDiagram::builder(context);
    diagram.add_entity(entity).unwrap();
    let diagram = diagram.build().unwrap();
    let region = MusicalRegion::new(
        &diagram,
        RegionSupport::Interval(FiniteInterval::new(0, DURATION_TICKS).unwrap()),
        [entity_id],
        [],
    )
    .unwrap();
    let analysis = Analysis::new(
        context,
        &region,
        AnalysisSpec::new(
            AnalysisFrameRef::new("neume.spectral.frame", "1").unwrap(),
            AnalysisKind::new("neume.spectral.authored-process").unwrap(),
            ExtensionPayload::new(),
            AnalysisProvenance::new(
                AnalysisMethod::new("neume.spectral.authored").unwrap(),
                PackageRef::new("org.neume.ratio-spectral", "1.0.0").unwrap(),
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
            RealizationKind::new("neume.spectral.target").unwrap(),
            ExtensionPayload::new(),
        )
        .unwrap();
    let sort = TransformSort::atom(TransformSortRef::new(
        PackageRef::new("org.neume.ratio-spectral", "1.0.0").unwrap(),
        context.model(),
        TransformSortName::new("ratio_sonority").unwrap(),
    ));
    let transform = TransformTerm::primitive(
        TransformSignature::new(sort.clone(), sort, TransformClass::TotalDeterministicPure),
        TransformName::new("neume.spectral.realize").unwrap(),
        ExtensionPayload::new(),
        None,
    )
    .unwrap();
    RealizationRequest::new(
        selected,
        RealizationRequestSpec::new(
            diagram,
            context.model().clone(),
            context.ensemble().clone(),
            transform,
            plan.realization_policy().unwrap(),
            DeterministicSeedPath::root(1_410),
            provenance("spectral.tutorial.request"),
        ),
    )
    .unwrap()
}

fn realize(
    context: MusicalContext,
    plan: &SpectralRealizationPlan,
) -> (RealizationRequest, neume_realize::RealizationSearchResult) {
    let request = request(&context, plan);
    let mut generators = CandidateGeneratorRegistry::new();
    plan.register_with(context, &mut generators).unwrap();
    let search = RealizationEngine::new(
        generators,
        HardConstraintRegistry::new(),
        SoftPolicyRegistry::new(),
    )
    .realize(std::slice::from_ref(&request))
    .unwrap();
    (request, search)
}

// ANCHOR: spectral_targets
fn verify_explicit_targets(plan: &SpectralRealizationPlan) {
    let voices = u32::try_from(plan.sonority().len()).unwrap();
    let (_, exact_search) = realize(context(true, voices), plan);
    let (_, midi_search) = realize(context(false, voices), plan);
    let exact = exact_search.selected()[0].candidate();
    let midi = midi_search.selected()[0].candidate();

    assert_eq!(spectral_candidate_target(exact).unwrap(), "exact_ratio");
    assert_eq!(
        spectral_candidate_target(midi).unwrap(),
        "midi_12edo_approximation"
    );
    assert_eq!(
        spectral_candidate_ratios(exact).unwrap(),
        spectral_candidate_ratios(midi).unwrap()
    );

    let reports = spectral_candidate_approximations(midi).unwrap();
    assert!(
        reports
            .iter()
            .any(|report| report.signed_error_millicents != 0)
    );
    assert_eq!(exact_search.summary().rejected_candidates, 1);
    assert_eq!(midi_search.summary().rejected_candidates, 1);
}
// ANCHOR_END: spectral_targets

fn exact_materialization(plan: &SpectralRealizationPlan) -> MaterializationPlan<RatioEvent> {
    let voices = u32::try_from(plan.sonority().len()).unwrap();
    let (request, search) = realize(context(true, voices), plan);
    let result = search.finalize(0, &request).unwrap();
    let mut materializers = MaterializationRegistry::<RatioEvent>::new();
    materializers
        .register(RatioMaterializer::from_plan(DURATION_TICKS, plan).unwrap())
        .unwrap();
    materializers
        .materialize(
            &MaterializerName::new("neume.spectral.materializer.ratio").unwrap(),
            &result,
        )
        .unwrap()
}

fn midi_materialization(plan: &SpectralRealizationPlan) -> MaterializationPlan<MidiEvent> {
    let voices = u32::try_from(plan.sonority().len()).unwrap();
    let (request, search) = realize(context(false, voices), plan);
    let result = search.finalize(0, &request).unwrap();
    let mut materializers = MaterializationRegistry::<MidiEvent>::new();
    materializers
        .register(MidiApproximationMaterializer::new(3_840, 82).unwrap())
        .unwrap();
    materializers
        .materialize(
            &MaterializerName::new("neume.spectral.materializer.midi").unwrap(),
            &result,
        )
        .unwrap()
}

fn payload_ratio(payload: &ExtensionPayload) -> f64 {
    let value = |name| {
        let key = ExtensionKey::new(name).unwrap();
        match payload.get(&key).unwrap() {
            ExtensionValue::Count(value) => *value as f64,
            other => panic!("ratio field `{name}` must be a count, got {other:?}"),
        }
    };
    value("numerator") / value("denominator")
}

fn interpolated_ratio(signal: &ControlSignal, tick: f64) -> f64 {
    let points = signal.points();
    if tick <= points[0].tick() as f64 {
        return payload_ratio(points[0].value());
    }
    for pair in points.windows(2) {
        if tick <= pair[1].tick() as f64 {
            let left_tick = pair[0].tick() as f64;
            let right_tick = pair[1].tick() as f64;
            let progress = (tick - left_tick) / (right_tick - left_tick);
            let left = payload_ratio(pair[0].value());
            let right = payload_ratio(pair[1].value());
            return left * (right / left).powf(progress);
        }
    }
    payload_ratio(points.last().unwrap().value())
}

fn render_exact_wav(
    pattern: &Pattern<RatioEvent>,
    controls: &[ControlSignal],
    path: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(pattern.len(), controls.len());
    let duration_seconds = DURATION_TICKS as f64 * 60.0 / (BPM * PPQ as f64);
    let frame_count = (duration_seconds * f64::from(SAMPLE_RATE)).round() as usize;
    let mut stereo = vec![0.0_f32; frame_count * 2];
    let mut phases = vec![0.0_f64; pattern.len()];
    let voice_count = pattern.len().max(1);

    for frame in 0..frame_count {
        let seconds = frame as f64 / f64::from(SAMPLE_RATE);
        let tick = seconds * BPM * PPQ as f64 / 60.0;
        let fade_in = (seconds / 3.0).clamp(0.0, 1.0);
        let fade_out = ((duration_seconds - seconds) / 4.0).clamp(0.0, 1.0);
        let global = fade_in * fade_out;
        let mut left = 0.0_f64;
        let mut right = 0.0_f64;

        for (voice, (event, control)) in pattern.events().iter().zip(controls).enumerate() {
            let entry = voice as f64 * 0.42;
            let voice_attack = ((seconds - entry) / 1.8).clamp(0.0, 1.0);
            let amplitude = event.amplitude_ratio().numerator() as f64
                / event.amplitude_ratio().denominator() as f64;
            let shimmer = 0.88 + 0.12 * (TAU * (0.021 + voice as f64 * 0.004) * seconds).sin();
            let frequency = 55.0 * interpolated_ratio(control, tick);
            phases[voice] = (phases[voice] + TAU * frequency / f64::from(SAMPLE_RATE)) % TAU;
            let sample = phases[voice].sin() * amplitude * voice_attack * shimmer * global;
            let pan = if voice_count == 1 {
                0.0
            } else {
                -0.78 + 1.56 * voice as f64 / (voice_count - 1) as f64
            };
            let angle = (pan + 1.0) * std::f64::consts::FRAC_PI_4;
            left += sample * angle.cos();
            right += sample * angle.sin();
        }
        stereo[frame * 2] = left as f32;
        stereo[frame * 2 + 1] = right as f32;
    }

    let peak = stereo.iter().copied().map(f32::abs).fold(0.0_f32, f32::max);
    let gain = if peak > 0.0 { 0.70 / peak } else { 1.0 };
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: SAMPLE_RATE,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut writer = hound::WavWriter::create(path, spec)?;
    for sample in stereo {
        writer.write_sample(sample * gain)?;
    }
    writer.finalize()?;
    Ok(())
}

// ANCHOR: spectral_render
fn write_spectral_study(
    wav_path: &Path,
    midi_path: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let plan = spectral_plan();
    verify_explicit_targets(&plan);

    let exact = exact_materialization(&plan);
    assert_eq!(exact.pattern().len(), 6);
    assert_eq!(exact.controls().len(), 6);
    assert_eq!(exact.provenance().len(), 12);
    render_exact_wav(exact.pattern(), exact.controls(), wav_path)?;

    let approximation = midi_materialization(&plan);
    assert!(approximation.controls().is_empty());
    assert_eq!(approximation.provenance().len(), 6);
    write_midi(
        approximation.pattern(),
        midi_path,
        BPM,
        u32::try_from(PPQ).unwrap(),
        "spectral-12edo-approximation",
        &[],
        Some(3_840),
    )?;
    Ok(())
}
// ANCHOR_END: spectral_render

fn collect_markdown(root: &Path, output: &mut String) {
    let mut paths = std::fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect::<Vec<_>>();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            collect_markdown(&path, output);
        } else if path.extension().and_then(|extension| extension.to_str()) == Some("md") {
            output.push_str(&std::fs::read_to_string(path).unwrap());
        }
    }
}

#[test]
fn spectral_tutorial_snippets_are_included_and_run() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut markdown = String::new();
    collect_markdown(
        &workspace.join("book/src/tutorials/14-spectral"),
        &mut markdown,
    );
    for anchor in SPECTRAL_ANCHORS {
        let include = format!("spectral_tutorial.rs:{anchor}}}}}");
        assert!(
            markdown.contains(&include),
            "missing include for `{anchor}`"
        );
    }

    let directory = tempfile::tempdir().unwrap();
    let wav = directory.path().join("spectral-study.wav");
    let midi = directory.path().join("spectral-approximation.mid");
    write_spectral_study(&wav, &midi).unwrap();
    assert!(wav.metadata().unwrap().len() > 1_000_000);
    assert!(midi.metadata().unwrap().len() > 100);
    let reader = hound::WavReader::open(wav).unwrap();
    assert_eq!(reader.spec().sample_rate, SAMPLE_RATE);
    assert_eq!(reader.spec().channels, 2);
}

#[test]
#[ignore = "writes the tutorial audio and MIDI artifacts on explicit request"]
fn write_spectral_study_artifacts() {
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let directory = workspace.join("target/book");
    std::fs::create_dir_all(&directory).unwrap();
    let wav = directory.join("spectral-study.wav");
    let midi = directory.join("spectral-12edo-approximation.mid");
    write_spectral_study(&wav, &midi).unwrap();
    println!("wrote {}", wav.display());
    println!("wrote {}", midi.display());
}
