//! Executable contracts for the SATB/counterpoint mdBook tutorial.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use neume_core::{Event, MidiEvent, Pattern};
use neume_genres::{
    CounterpointHarmony, CounterpointMaterializer, CounterpointPlan, CounterpointSpec,
    ManualVoiceAnchor, SatbRanges, SatbVoice, VoiceRange, counterpoint_candidate_history,
    counterpoint_candidate_notes,
};
use neume_output::write_midi;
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
use neume_synth::DefaultSynth;
use neume_synth::patch::PatchField;
use neume_transform::{
    TransformClass, TransformName, TransformSignature, TransformSort, TransformSortName,
    TransformSortRef, TransformTerm,
};

const PPQ: u32 = 480;
const FRAME_TICKS: i64 = 960;
const BPM: f64 = 72.0;
const SAMPLE_RATE: u32 = 48_000;
const TAIL_SECONDS: f64 = 3.0;
const FRAME_COUNT: usize = 16;
const MATERIALIZER: &str = "neume.genres.counterpoint.materializer.midi";
const PACKAGE: &str = "org.neume.traditions.counterpoint";
const TUTORIAL_ANCHORS: &[&str] = &[
    "canticle_harmony",
    "canticle_anchors",
    "canticle_plan",
    "canticle_realization",
    "canticle_target",
    "canticle_render",
];

// ANCHOR: canticle_harmony
fn evening_canticle_harmony() -> Result<Vec<CounterpointHarmony>, Box<dyn std::error::Error>> {
    [
        &[0, 4, 7][..],     // C
        &[2, 5, 7, 11][..], // G7
        &[0, 4, 7][..],     // C
        &[2, 7, 11][..],    // G
        &[2, 5, 9][..],     // Dm
        &[0, 4, 9][..],     // Am
        &[2, 7, 11][..],    // G
        &[0, 4, 7][..],     // C
        &[0, 4, 9][..],     // Am
        &[2, 5, 9][..],     // Dm
        &[2, 7, 11][..],    // G
        &[0, 5, 9][..],     // F
        &[4, 7, 11][..],    // Em
        &[2, 5, 9][..],     // Dm
        &[2, 5, 7, 11][..], // G7
        &[0, 4, 7][..],     // C
    ]
    .into_iter()
    .map(|pitch_classes| {
        CounterpointHarmony::prescribed(pitch_classes.iter().copied()).map_err(Into::into)
    })
    .collect()
}
// ANCHOR_END: canticle_harmony

// ANCHOR: canticle_anchors
fn evening_canticle_anchors() -> Vec<ManualVoiceAnchor> {
    let soprano = [
        72, 74, 76, 79, 77, 76, 74, 72, 76, 77, 79, 81, 79, 77, 74, 72,
    ];
    let mut anchors = soprano
        .into_iter()
        .enumerate()
        .map(|(position, pitch)| ManualVoiceAnchor::new(position, SatbVoice::Soprano, pitch))
        .collect::<Vec<_>>();

    // A singable authored bass gives the search a phrase-level foundation.
    for (position, pitch) in [
        (0, 48),
        (1, 47),
        (2, 48),
        (3, 50),
        (4, 50),
        (5, 52),
        (6, 55),
        (7, 48),
        (8, 48),
        (9, 53),
        (10, 50),
        (11, 53),
        (12, 52),
        (13, 53),
        (14, 53),
        (15, 48),
    ] {
        anchors.push(ManualVoiceAnchor::new(position, SatbVoice::Bass, pitch));
    }

    // The tenor is authored as a melodic line. Four alto notes remain open,
    // so the engine must choose them as part of the complete legal path.
    for (position, (tenor, alto)) in [
        (55, 64),
        (55, 65),
        (55, 67),
        (55, 67),
        (62, 69),
        (60, 72),
        (59, 67),
        (60, 67),
        (60, 72),
        (62, 69),
        (62, 71),
        (60, 69),
        (64, 71),
        (57, 65),
        (53, 65),
        (55, 64),
    ]
    .into_iter()
    .enumerate()
    {
        anchors.push(ManualVoiceAnchor::new(position, SatbVoice::Tenor, tenor));
        if !matches!(position, 1 | 5 | 9 | 13) {
            anchors.push(ManualVoiceAnchor::new(position, SatbVoice::Alto, alto));
        }
    }
    anchors
}
// ANCHOR_END: canticle_anchors

fn satb_ranges() -> Result<SatbRanges, Box<dyn std::error::Error>> {
    Ok(SatbRanges {
        bass: VoiceRange::new(43, 55)?,
        tenor: VoiceRange::new(48, 64)?,
        alto: VoiceRange::new(55, 72)?,
        soprano: VoiceRange::new(72, 81)?,
    })
}

// ANCHOR: canticle_plan
fn evening_canticle_plan() -> Result<CounterpointPlan, Box<dyn std::error::Error>> {
    let mut spec = CounterpointSpec::chorale(satb_ranges()?);
    spec.global_motion_weight = 2;
    for anchor in evening_canticle_anchors() {
        spec = spec.with_anchor(anchor);
    }
    Ok(CounterpointPlan::new(evening_canticle_harmony()?, spec)?.with_maximum_candidates(4_096)?)
}
// ANCHOR_END: canticle_plan

fn musical_context() -> Result<MusicalContext, Box<dyn std::error::Error>> {
    let theory = TheoryRef::new("neume.counterpoint.theory", "1")?;
    let model = ModelRef::new(
        &theory,
        "neume.counterpoint.model.satb",
        "1",
        ModelContextRequirements::new(),
    )?;
    Ok(MusicalContext::builder(
        theory,
        model,
        TemporalContext::Free,
        DeterministicSeedPath::root(0xCA17_1C1E),
    )
    .with_ensemble(EnsembleCapabilities::new().with_max_simultaneous_entities(4)?)
    .build()?)
}

fn structural_provenance(
    operation: &str,
) -> Result<StructuralProvenance, Box<dyn std::error::Error>> {
    Ok(StructuralProvenance::new(
        PackageRef::new(PACKAGE, "1.0.0")?,
        StructuralOperation::new(operation)?,
        [ProvenanceSource::whole(SourceReference::new(
            "book.counterpoint.evening_canticle",
        )?)],
        ExtensionPayload::new(),
    )?)
}

fn realization_request(
    context: &MusicalContext,
    plan: &CounterpointPlan,
    position: usize,
    policy: RealizationPolicy,
) -> Result<RealizationRequest, Box<dyn std::error::Error>> {
    let entity = Entity::new(
        context,
        EntityKey::new(format!("evening_canticle.harmony.{position}"))?,
        EntityKind::new("neume.genres.counterpoint.harmony")?,
        ExtensionPayload::new(),
    );
    let entity_id = entity.id();
    let mut builder = MusicalDiagram::builder(context);
    builder.add_entity(entity)?;
    let diagram = builder.build()?;
    let region = MusicalRegion::new(
        &diagram,
        RegionSupport::Interval(FiniteInterval::new(0, FRAME_TICKS)?),
        [entity_id],
        [],
    )?;
    let analysis = Analysis::new(
        context,
        &region,
        AnalysisSpec::new(
            AnalysisFrameRef::new("neume.counterpoint.frame", "1")?,
            AnalysisKind::new("neume.counterpoint.realization")?,
            ExtensionPayload::new(),
            AnalysisProvenance::new(
                AnalysisMethod::new("neume.counterpoint.authored")?,
                PackageRef::new(PACKAGE, "1.0.0")?,
                [],
                ExtensionPayload::new(),
            )?,
            AnalysisAuthority::Authored,
            AnalysisStatus::Prescriptive,
        ),
    )?;
    let analysis_id = analysis.id();
    let mut overlay = AnalysisOverlay::new(&region);
    overlay.add(analysis)?;
    let selected = overlay.select_for_realization(
        analysis_id,
        RealizationKind::new("neume.counterpoint.satb")?,
        ExtensionPayload::new(),
    )?;
    let sort = TransformSort::atom(TransformSortRef::new(
        PackageRef::new(PACKAGE, "1.0.0")?,
        context.model(),
        TransformSortName::new("harmony")?,
    ));
    let transform = TransformTerm::primitive(
        TransformSignature::new(sort.clone(), sort, TransformClass::TotalDeterministicPure),
        TransformName::new("neume.counterpoint.realize.satb")?,
        ExtensionPayload::new(),
        None,
    )?;
    let anchors = anchors_for_position(context, plan, position, entity_id)?;
    Ok(RealizationRequest::new(
        selected,
        RealizationRequestSpec::new(
            diagram,
            context.model().clone(),
            context.ensemble().clone(),
            transform,
            policy,
            DeterministicSeedPath::root(0xCA17_1C1E + u64::try_from(position)?),
            structural_provenance("satb.request")?,
        )
        .with_anchors(anchors),
    )?)
}

fn anchors_for_position(
    context: &MusicalContext,
    plan: &CounterpointPlan,
    position: usize,
    abstract_entity: EntityId,
) -> Result<Vec<RealizationAnchor>, Box<dyn std::error::Error>> {
    plan.spec()
        .anchors
        .iter()
        .filter(|anchor| anchor.position == position)
        .map(|anchor| {
            anchor
                .realization_anchor(context, abstract_entity)
                .map_err(Into::into)
        })
        .collect()
}

struct SatbRealization {
    pattern: Pattern<MidiEvent>,
    selected_notes: Vec<[u8; 4]>,
    generated_candidates: usize,
    rejected_candidates: usize,
    evaluated_transitions: usize,
}

// ANCHOR: canticle_realization
fn realize_evening_canticle() -> Result<SatbRealization, Box<dyn std::error::Error>> {
    let context = musical_context()?;
    let plan = evening_canticle_plan()?;
    let policy = plan.realization_policy()?;
    let requests = (0..plan.frames().len())
        .map(|position| realization_request(&context, &plan, position, policy.clone()))
        .collect::<Result<Vec<_>, _>>()?;

    let mut generators = CandidateGeneratorRegistry::new();
    let mut hard = HardConstraintRegistry::new();
    let mut soft = SoftPolicyRegistry::new();
    plan.register_with(context, &mut generators, &mut hard, &mut soft)?;
    let search = RealizationEngine::new(generators, hard, soft).realize(&requests)?;

    let selected_notes = search
        .selected()
        .iter()
        .map(|selection| counterpoint_candidate_notes(selection.candidate()))
        .collect::<Result<Vec<_>, _>>()?;
    let final_history =
        counterpoint_candidate_history(search.selected().last().unwrap().candidate())?;
    assert_eq!(selected_notes, final_history);
    assert_eq!(search.transitions().len(), FRAME_COUNT - 1);
    assert!(
        search
            .transitions()
            .iter()
            .all(|transition| transition.correspondence().branches().len() == 4)
    );
    for anchor in &plan.spec().anchors {
        assert_eq!(
            selected_notes[anchor.position][voice_index(anchor.voice)],
            anchor.pitch
        );
    }

    let mut materializers = MaterializationRegistry::new();
    materializers.register(CounterpointMaterializer::new(FRAME_TICKS, 76)?)?;
    let materializer_name = MaterializerName::new(MATERIALIZER)?;
    let mut structural = Pattern::empty("evening-canticle-structural-satb");
    for (position, request) in requests.iter().enumerate() {
        let result = search.finalize(position, request)?;
        let materialized = materializers.materialize(&materializer_name, &result)?;
        let playback = materialized.for_use(MaterializationUse::Playback);
        assert_eq!(playback.pattern().len(), 4);
        assert_eq!(playback.provenance().len(), 4);
        structural = structural.merge(
            &playback
                .pattern()
                .clone()
                .shift(i64::try_from(position)? * FRAME_TICKS),
        );
    }

    Ok(SatbRealization {
        pattern: structural,
        selected_notes,
        generated_candidates: search.summary().generated_candidates,
        rejected_candidates: search.summary().rejected_candidates,
        evaluated_transitions: search.summary().evaluated_transitions,
    })
}
// ANCHOR_END: canticle_realization

const fn voice_index(voice: SatbVoice) -> usize {
    match voice {
        SatbVoice::Bass => 0,
        SatbVoice::Tenor => 1,
        SatbVoice::Alto => 2,
        SatbVoice::Soprano => 3,
    }
}

// ANCHOR: canticle_target
fn evening_canticle_target() -> Result<SatbRealization, Box<dyn std::error::Error>> {
    let realization = realize_evening_canticle()?;
    let velocities = [
        66, 68, 72, 76, 74, 72, 68, 62, 68, 72, 76, 80, 77, 74, 72, 66,
    ];
    let events = realization
        .pattern
        .events()
        .iter()
        .map(|event| {
            let position = usize::try_from(event.start_tick() / FRAME_TICKS)?;
            let duration = match position {
                7 => 840,    // breathe between the two phrases
                15 => 1_920, // let the final tonic settle
                _ => 920,
            };
            Ok(MidiEvent::new(
                event.start_tick(),
                duration,
                event.pitch(),
                velocities[position],
                event.channel(),
            )?)
        })
        .collect::<Result<Vec<_>, Box<dyn std::error::Error>>>()?;
    Ok(SatbRealization {
        pattern: Pattern::from_events(events, "evening-canticle"),
        ..realization
    })
}
// ANCHOR_END: canticle_target

#[derive(Clone, Copy, Debug)]
struct SynthCommand {
    frame: usize,
    note_on: bool,
    channel: u8,
    pitch: u8,
    velocity: u8,
}

fn tick_to_frame(tick: i64) -> usize {
    let seconds = tick as f64 * 60.0 / (BPM * f64::from(PPQ));
    (seconds * f64::from(SAMPLE_RATE)).round() as usize
}

fn configure_synth() -> Result<DefaultSynth, Box<dyn std::error::Error>> {
    let mut synth = DefaultSynth::new(SAMPLE_RATE as f32);
    for channel in 0..4 {
        synth
            .set_program(channel, "choir")
            .map_err(|name| format!("missing built-in preset `{name}`"))?;
    }
    for (channel, gain, pan, reverb, cutoff) in [
        (0, 0.27, -0.10, 0.22, 3_600.0),
        (1, 0.23, -0.28, 0.27, 4_600.0),
        (2, 0.22, 0.28, 0.27, 5_400.0),
        (3, 0.25, 0.10, 0.30, 6_200.0),
    ] {
        synth.set_patch_field(channel, PatchField::Gain, gain);
        synth.set_patch_field(channel, PatchField::Pan, pan);
        synth.set_patch_field(channel, PatchField::ReverbSend, reverb);
        synth.set_patch_field(channel, PatchField::Cutoff, cutoff);
        synth.set_patch_field(channel, PatchField::AmpAttack, 0.07);
        synth.set_patch_field(channel, PatchField::AmpRelease, 0.55);
    }
    Ok(synth)
}

fn synth_commands(pattern: &Pattern<MidiEvent>) -> Vec<SynthCommand> {
    let mut commands = Vec::with_capacity(pattern.len() * 2);
    for event in pattern.events() {
        commands.push(SynthCommand {
            frame: tick_to_frame(event.start_tick()),
            note_on: true,
            channel: event.channel(),
            pitch: event.pitch(),
            velocity: event.velocity(),
        });
        commands.push(SynthCommand {
            frame: tick_to_frame(event.end_tick()),
            note_on: false,
            channel: event.channel(),
            pitch: event.pitch(),
            velocity: 0,
        });
    }
    commands.sort_by_key(|command| (command.frame, command.note_on));
    commands
}

fn render_synth(
    pattern: &Pattern<MidiEvent>,
    span_ticks: i64,
    path: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    const BLOCK_FRAMES: usize = 256;
    let mut synth = configure_synth()?;
    let commands = synth_commands(pattern);
    let total_frames = tick_to_frame(span_ticks) + (TAIL_SECONDS * f64::from(SAMPLE_RATE)) as usize;
    let mut stereo = Vec::with_capacity(total_frames * 2);
    let mut command_index = 0;
    let mut block_start = 0;
    while block_start < total_frames {
        let frames = BLOCK_FRAMES.min(total_frames - block_start);
        let block_end = block_start + frames;
        while command_index < commands.len() && commands[command_index].frame < block_end {
            let command = commands[command_index];
            let offset = u32::try_from(command.frame.saturating_sub(block_start))?;
            if command.note_on {
                synth.note_on(command.channel, command.pitch, command.velocity, offset);
            } else {
                synth.note_off(command.channel, command.pitch, offset);
            }
            command_index += 1;
        }
        let mut block = vec![0.0_f32; frames * 2];
        synth.render_block(&mut block, u32::try_from(frames)?);
        stereo.extend(block);
        block_start = block_end;
    }
    let peak = stereo.iter().copied().map(f32::abs).fold(0.0_f32, f32::max);
    let gain = if peak > 0.0 { 0.56 / peak } else { 1.0 };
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

// ANCHOR: canticle_render
fn write_evening_canticle(
    wav_path: &Path,
    midi_path: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let realization = evening_canticle_target()?;
    let span_ticks = i64::try_from(FRAME_COUNT + 1)? * FRAME_TICKS;
    render_synth(&realization.pattern, span_ticks, wav_path)?;
    write_midi(
        &realization.pattern,
        midi_path,
        BPM,
        PPQ,
        "evening-canticle",
        &[],
        Some(span_ticks),
    )?;
    Ok(())
}
// ANCHOR_END: canticle_render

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
fn satb_counterpoint_tutorial_snippets_are_included_and_run() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut markdown = String::new();
    collect_markdown(
        &workspace.join("book/src/tutorials/18-satb-counterpoint"),
        &mut markdown,
    );
    for anchor in TUTORIAL_ANCHORS {
        let include = format!("satb_counterpoint_tutorial.rs:{anchor}}}}}");
        assert!(
            markdown.contains(&include),
            "missing include for `{anchor}`"
        );
    }

    let realization = evening_canticle_target().unwrap();
    assert_eq!(realization.pattern.len(), FRAME_COUNT * 4);
    assert_eq!(realization.selected_notes.len(), FRAME_COUNT);
    assert!(realization.generated_candidates > FRAME_COUNT);
    assert!(realization.rejected_candidates > 0);
    assert!(realization.evaluated_transitions > 0);
    assert_eq!(
        realization
            .pattern
            .events()
            .iter()
            .map(MidiEvent::channel)
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([0, 1, 2, 3])
    );

    let directory = tempfile::tempdir().unwrap();
    let wav = directory.path().join("evening-canticle.wav");
    let midi = directory.path().join("evening-canticle.mid");
    write_evening_canticle(&wav, &midi).unwrap();
    assert!(wav.metadata().unwrap().len() > 11_000_000);
    assert!(midi.metadata().unwrap().len() > 500);
    let reader = hound::WavReader::open(wav).unwrap();
    assert_eq!(reader.spec().sample_rate, SAMPLE_RATE);
    assert_eq!(reader.spec().channels, 2);
}

#[test]
#[ignore = "writes the tutorial audio and MIDI artifacts on explicit request"]
fn write_satb_counterpoint_artifacts() {
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let directory = workspace.join("target/book");
    std::fs::create_dir_all(&directory).unwrap();
    let wav = directory.join("evening-canticle.wav");
    let midi = directory.join("evening-canticle.mid");
    write_evening_canticle(&wav, &midi).unwrap();
    println!("wrote {}", wav.display());
    println!("wrote {}", midi.display());
}
