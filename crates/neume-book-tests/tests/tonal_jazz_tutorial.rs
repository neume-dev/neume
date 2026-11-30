//! Executable contracts for the tonal/jazz keyboard mdBook tutorial.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use neume_cat::registration::StableKey;
use neume_core::ticks::Meter;
use neume_core::{Event, HarmonicContext, MidiEvent, Pattern};
use neume_output::write_midi;
use neume_package::{ComponentRequest, PackageRegistry, PackageValue, RegistryId};
use neume_pattern_transform::{PatternTransformContext, Selector, realize_cell};
use neume_realize::{
    CandidateGeneratorRegistry, HardConstraintRegistry, MaterializationRegistry,
    MaterializationUse, RealizationEngine, RealizationPolicy, RealizationRequest,
    RealizationRequestSpec, SoftPolicyRegistry, StructuralOperation, StructuralProvenance,
};
use neume_stoch::SeedPath;
use neume_structure::{
    Analysis, AnalysisAuthority, AnalysisFrameRef, AnalysisKind, AnalysisMethod, AnalysisOverlay,
    AnalysisProvenance, AnalysisSpec, AnalysisStatus, DeterministicSeedPath, EnsembleCapabilities,
    Entity, EntityKey, EntityKind, ExtensionField, ExtensionKey, ExtensionPayload, ExtensionText,
    ExtensionValue, FiniteInterval, MeterContext, ModelContextRequirements, ModelRef,
    MusicalContext, MusicalDiagram, MusicalRegion, PackageRef, ProvenanceSource, RealizationKind,
    RegionSupport, SourceReference, TemporalContext, TheoryRef,
};
use neume_synth::DefaultSynth;
use neume_synth::patch::PatchField;
use neume_tonal::{
    ArpeggioMotion, ChordSymbol, Doubling, HarmonicFunction, KeyboardMaterializationSpec,
    KeyboardVoicingPlan, KeyboardVoicingSpec, MidiRange, PhraseMotion, TONAL_PACKAGE_ID,
    TONAL_PACKAGE_VERSION, TONAL_WALKING_BASS_PLAN_COMPONENT, TonalChord, TonalFigurationPlan,
    TonalProgressionEdge, TonalProgressionNode, TonalProgressionRecipe, TonalProgressionRelation,
    TonalSonority, VoicingTexture, decode_tonal_figuration_plan, register_keyboard_runtime,
    tonal_package_definition,
};
use neume_transform::{
    TransformClass, TransformName, TransformSignature, TransformSort, TransformSortName,
    TransformSortRef, TransformTerm,
};

const PPQ: u32 = 480;
const BAR_TICKS: i64 = 1_920;
const BPM: f64 = 108.0;
const SAMPLE_RATE: u32 = 48_000;
const TAIL_SECONDS: f64 = 3.0;
const BAR_COUNT: usize = 24;

fn chord(symbol: &str) -> Result<TonalChord, Box<dyn std::error::Error>> {
    match ChordSymbol::parse(symbol)?.into_sonority() {
        TonalSonority::Chord(chord) => Ok(chord),
        TonalSonority::Polychord(_) => Err("this form expects one chord per position".into()),
    }
}

// ANCHOR: afterglow_form
fn afterglow_form() -> Result<Vec<TonalChord>, Box<dyn std::error::Error>> {
    use HarmonicFunction::{Chromatic, Dominant, Predominant, Tonic};

    let changes = [
        ("a1_1", "Dm9", Predominant),
        ("a1_2", "G13", Dominant),
        ("a1_3", "Cmaj9", Tonic),
        ("a1_4", "A7(b9)", Dominant),
        ("a1_5", "Dm9", Predominant),
        ("a1_6", "G13", Dominant),
        ("a1_7", "Cmaj9", Tonic),
        ("a1_8", "A7(b9)", Dominant),
        ("a2_1", "Dm9", Predominant),
        ("a2_2", "G13", Dominant),
        ("a2_3", "Cmaj9", Tonic),
        ("a2_4", "C#dim7", Chromatic),
        ("a2_5", "Dm9", Predominant),
        ("a2_6", "G13", Dominant),
        ("a2_7", "Cmaj9", Tonic),
        ("a2_8", "Cmaj9", Tonic),
        ("b_1", "F#hdim7", Predominant),
        ("b_2", "B7(b9)", Dominant),
        ("b_3", "Em9", Tonic),
        ("b_4", "A13", Dominant),
        ("b_5", "Dm9", Predominant),
        ("b_6", "G7(b9,#5)", Dominant),
        ("b_7", "Cmaj9", Tonic),
        ("b_8", "Cmaj9", Tonic),
    ];
    let nodes = changes
        .iter()
        .map(|(id, symbol, function)| Ok(TonalProgressionNode::new(*id, chord(symbol)?, *function)))
        .collect::<Result<Vec<_>, Box<dyn std::error::Error>>>()?;
    let edges = (0..nodes.len())
        .map(|from| {
            let to = (from + 1) % nodes.len();
            TonalProgressionEdge::new(
                from,
                to,
                TonalProgressionRelation::Functional {
                    from: nodes[from].function(),
                    to: nodes[to].function(),
                },
                1,
            )
        })
        .collect::<Vec<_>>();
    let recipe = TonalProgressionRecipe::new(
        "afterglow",
        "Original electronic jazz study; broad functional labels in C major",
        nodes,
        edges,
        0,
    )?;
    let walk = recipe.walk(BAR_COUNT as u32, &SeedPath::root(0xA17E_6A10))?;
    assert_eq!(walk.chords().len(), BAR_COUNT);
    assert_eq!(walk.relations().len(), BAR_COUNT - 1);
    Ok(walk.chords().to_vec())
}
// ANCHOR_END: afterglow_form

// ANCHOR: global_keyboard_plan
fn global_keyboard_plan(
    progression: Vec<TonalChord>,
) -> Result<KeyboardVoicingPlan, Box<dyn std::error::Error>> {
    let spec = KeyboardVoicingSpec::close(MidiRange::new(48, 88)?)
        .with_texture(VoicingTexture::Drop2)
        .with_doubling(Doubling::None)
        .with_motion(ArpeggioMotion::Block, PhraseMotion::Sustain);
    Ok(KeyboardVoicingPlan::new(progression, spec)?.with_maximum_candidates(24)?)
}
// ANCHOR_END: global_keyboard_plan

fn musical_context() -> Result<MusicalContext, Box<dyn std::error::Error>> {
    let theory = TheoryRef::new("neume.tonal.theory", "1")?;
    let model = ModelRef::new(
        &theory,
        "neume.tonal.model.keyboard",
        "1",
        ModelContextRequirements::new(),
    )?;
    Ok(MusicalContext::builder(
        theory,
        model,
        TemporalContext::Meter(MeterContext::new(4, 4)?),
        DeterministicSeedPath::root(0xA17E_6A10),
    )
    .with_ensemble(EnsembleCapabilities::new().with_max_simultaneous_entities(8)?)
    .build()?)
}

fn structural_provenance(
    operation: &str,
) -> Result<StructuralProvenance, Box<dyn std::error::Error>> {
    Ok(StructuralProvenance::new(
        PackageRef::new(TONAL_PACKAGE_ID, TONAL_PACKAGE_VERSION.to_string())?,
        StructuralOperation::new(operation)?,
        [ProvenanceSource::whole(SourceReference::new(
            "book.tonal_jazz.afterglow",
        )?)],
        ExtensionPayload::new(),
    )?)
}

fn realization_request(
    context: &MusicalContext,
    chord: &TonalChord,
    position: usize,
    policy: RealizationPolicy,
) -> Result<RealizationRequest, Box<dyn std::error::Error>> {
    let entity = Entity::new(
        context,
        EntityKey::new(format!("afterglow.chord.{position}"))?,
        EntityKind::new("neume.tonal.chord")?,
        ExtensionPayload::from_fields([ExtensionField::new(
            ExtensionKey::new("symbol")?,
            ExtensionValue::Text(ExtensionText::new(ChordSymbol::from(chord.clone()).emit())?),
        )])?,
    );
    let entity_id = entity.id();
    let mut builder = MusicalDiagram::builder(context);
    builder.add_entity(entity)?;
    let diagram = builder.build()?;
    let region = MusicalRegion::new(
        &diagram,
        RegionSupport::Interval(FiniteInterval::new(0, BAR_TICKS)?),
        [entity_id],
        [],
    )?;
    let analysis = Analysis::new(
        context,
        &region,
        AnalysisSpec::new(
            AnalysisFrameRef::new("neume.tonal.frame", "1")?,
            AnalysisKind::new("neume.tonal.keyboard_voicing")?,
            ExtensionPayload::new(),
            AnalysisProvenance::new(
                AnalysisMethod::new("neume.tonal.authored")?,
                PackageRef::new(TONAL_PACKAGE_ID, TONAL_PACKAGE_VERSION.to_string())?,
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
        RealizationKind::new("neume.tonal.keyboard")?,
        ExtensionPayload::new(),
    )?;
    let sort = TransformSort::atom(TransformSortRef::new(
        PackageRef::new(TONAL_PACKAGE_ID, TONAL_PACKAGE_VERSION.to_string())?,
        context.model(),
        TransformSortName::new("chord")?,
    ));
    let transform = TransformTerm::primitive(
        TransformSignature::new(sort.clone(), sort, TransformClass::TotalDeterministicPure),
        TransformName::new("neume.tonal.realize.keyboard")?,
        ExtensionPayload::new(),
        None,
    )?;
    Ok(RealizationRequest::new(
        selected,
        RealizationRequestSpec::new(
            diagram,
            context.model().clone(),
            context.ensemble().clone(),
            transform,
            policy,
            DeterministicSeedPath::root(0xA17E_6A10 + position as u64),
            structural_provenance("keyboard.request")?,
        ),
    )?)
}

#[derive(Debug)]
struct KeyboardRealization {
    comping: Pattern<MidiEvent>,
    voicings: Vec<Vec<u8>>,
    generated_candidates: usize,
    evaluated_transitions: usize,
}

fn swing_sixteenth(position: i32) -> i64 {
    let eighth = i64::from(position) / 2;
    let sixteenth = i64::from(position).rem_euclid(2);
    let beat = eighth / 2;
    let within_beat = eighth % 2;
    let swing_eighth = if within_beat == 0 { 0 } else { 320 };
    beat * i64::from(PPQ) + swing_eighth + sixteenth * 80
}

fn comping_from_voicings(
    voicings: &[Vec<u8>],
) -> Result<Pattern<MidiEvent>, Box<dyn std::error::Error>> {
    let cell = neume_genres::figuration_cell("charleston_comp")
        .ok_or("missing built-in `charleston_comp` cell")?;
    let phases = cell
        .steps
        .iter()
        .map(|step| step.position)
        .collect::<BTreeSet<_>>();
    let mut events = Vec::new();
    for (bar, notes) in voicings.iter().enumerate() {
        let bar_start = i64::try_from(bar)? * BAR_TICKS;
        for phase in &phases {
            let onset = swing_sixteenth(*phase);
            let duration = match *phase {
                0 => 540,
                6 => 300,
                _ => 360,
            };
            let velocity: u8 = match bar {
                0..=7 => 58,
                8..=15 => 62,
                16..=21 => 68,
                _ => 54,
            };
            for (voice, pitch) in notes.iter().copied().enumerate() {
                let rolled = i64::try_from(voice)? * 8;
                events.push(MidiEvent::new(
                    bar_start + onset + rolled,
                    duration - rolled,
                    pitch,
                    velocity.saturating_sub(u8::try_from(voice)? * 2),
                    0,
                )?);
            }
        }
    }
    Ok(Pattern::from_events(events, "afterglow-comping"))
}

// ANCHOR: afterglow_keyboard
fn realize_afterglow_keyboard(
    plan: &KeyboardVoicingPlan,
) -> Result<KeyboardRealization, Box<dyn std::error::Error>> {
    let context = musical_context()?;
    let policy = plan.realization_policy()?;
    let requests = plan
        .progression()
        .iter()
        .enumerate()
        .map(|(position, chord)| realization_request(&context, chord, position, policy.clone()))
        .collect::<Result<Vec<_>, _>>()?;

    let mut generators = CandidateGeneratorRegistry::new();
    let mut hard = HardConstraintRegistry::new();
    let mut soft = SoftPolicyRegistry::new();
    let mut materializers = MaterializationRegistry::new();
    let registration = register_keyboard_runtime(
        plan,
        context,
        KeyboardMaterializationSpec::new(BAR_TICKS, 64, 0)?,
        &mut generators,
        &mut hard,
        &mut soft,
        &mut materializers,
    )?;
    let search = RealizationEngine::new(generators, hard, soft).realize(&requests)?;
    let mut voicings = Vec::with_capacity(requests.len());
    for (position, request) in requests.iter().enumerate() {
        let result = search.finalize(position, request)?;
        let materialized = materializers.materialize(registration.materializer(), &result)?;
        let playback = materialized.for_use(MaterializationUse::Playback);
        voicings.push(
            playback
                .pattern()
                .events()
                .iter()
                .map(MidiEvent::pitch)
                .collect::<Vec<_>>(),
        );
    }
    Ok(KeyboardRealization {
        comping: comping_from_voicings(&voicings)?,
        voicings,
        generated_candidates: search.summary().generated_candidates,
        evaluated_transitions: search.summary().evaluated_transitions,
    })
}
// ANCHOR_END: afterglow_keyboard

fn key(value: &str) -> Result<StableKey, Box<dyn std::error::Error>> {
    Ok(StableKey::new(value)?)
}

// ANCHOR: walking_figuration
fn walking_figuration(
    progression: &[TonalChord],
) -> Result<TonalFigurationPlan, Box<dyn std::error::Error>> {
    let mut registry = PackageRegistry::new(RegistryId::new("book.afterglow.registry")?);
    let snapshot = registry.register(tonal_package_definition()?)?;
    let input = progression
        .iter()
        .cloned()
        .map(TonalSonority::Chord)
        .map(|sonority| neume_tonal::encode_sonority_value(&sonority))
        .collect::<Vec<_>>();
    let parameters = BTreeMap::from([
        (key("low")?, PackageValue::Integer(36)),
        (key("high")?, PackageValue::Integer(57)),
        (key("accent")?, PackageValue::Integer(82)),
        (key("main")?, PackageValue::Integer(74)),
        (key("ghost")?, PackageValue::Integer(60)),
        (key("maximum_candidates")?, PackageValue::Integer(24)),
    ]);
    let encoded = snapshot.invoke(
        &key(TONAL_WALKING_BASS_PLAN_COMPONENT)?,
        &ComponentRequest::new(PackageValue::List(input)).with_parameters(parameters),
    )?;
    let plan = decode_tonal_figuration_plan(&encoded)?;
    assert_eq!(plan.cell_name(), "walking_4");
    assert!(
        plan.cell()
            .steps
            .iter()
            .any(|step| { matches!(step.selector, Selector::Approach(-1)) })
    );
    Ok(plan)
}
// ANCHOR_END: walking_figuration

struct PositionHarmony<'a> {
    current: &'a TonalChord,
    next: &'a TonalChord,
}

impl HarmonicContext for PositionHarmony<'_> {
    fn name(&self) -> &'static str {
        "afterglow-position"
    }

    fn pitch_classes_at(&self, tick: i64) -> Vec<u8> {
        let chord = if tick >= BAR_TICKS {
            self.next
        } else {
            self.current
        };
        chord.realize().pitch_classes().into_iter().collect()
    }

    fn root_at(&self, tick: i64) -> u8 {
        if tick >= BAR_TICKS {
            self.next
        } else {
            self.current
        }
        .root()
        .pitch_class()
        .value() as u8
    }
}

fn realize_walking_bass(
    plan: &TonalFigurationPlan,
) -> Result<Pattern<MidiEvent>, Box<dyn std::error::Error>> {
    let progression = plan.harmony().progression();
    let mut bass = Pattern::empty("afterglow-walking-bass");
    for (position, current) in progression.iter().enumerate() {
        let next = progression
            .get(position + 1)
            .unwrap_or(&progression[position]);
        let context = PatternTransformContext {
            span: BAR_TICKS,
            cycle: Meter::standard().to_cycle(),
            ppq: PPQ,
            channel: 1,
            voice_name: format!("afterglow-bass-{position}"),
            seed_path: SeedPath::root(0xBA55 + position as u64),
            seed_occurrence: 0,
            seed_override: None,
        };
        let bar = realize_cell(
            plan.cell(),
            &PositionHarmony { current, next },
            (
                plan.harmony().spec().range.low,
                plan.harmony().spec().range.high,
            ),
            plan.velocities(),
            1,
            &context,
        )?
        .shift(i64::try_from(position)? * BAR_TICKS);
        bass = bass.merge(&bar);
    }
    Ok(bass)
}

fn note(
    bar: usize,
    triplet_unit: i64,
    duration_units: i64,
    pitch: u8,
    velocity: u8,
) -> Result<MidiEvent, Box<dyn std::error::Error>> {
    let triplet = i64::from(PPQ) / 3;
    Ok(MidiEvent::new(
        i64::try_from(bar)? * BAR_TICKS + triplet_unit * triplet,
        duration_units * triplet - 20,
        pitch,
        velocity,
        2,
    )?)
}

fn afterglow_melody() -> Result<Pattern<MidiEvent>, Box<dyn std::error::Error>> {
    let phrases: &[&[(i64, i64, u8)]] = &[
        &[(0, 3, 74), (3, 2, 77), (5, 1, 81), (6, 3, 84), (9, 3, 81)],
        &[
            (0, 2, 83),
            (2, 1, 81),
            (3, 3, 79),
            (6, 2, 76),
            (8, 1, 77),
            (9, 3, 74),
        ],
        &[(0, 3, 76), (3, 3, 79), (6, 2, 83), (8, 1, 81), (9, 3, 79)],
        &[(0, 3, 73), (3, 2, 76), (5, 1, 79), (6, 3, 82), (9, 2, 81)],
        &[(0, 2, 77), (2, 1, 76), (3, 3, 74), (6, 3, 69), (9, 3, 72)],
        &[(0, 3, 71), (3, 2, 74), (5, 1, 76), (6, 3, 77), (9, 3, 81)],
        &[(0, 3, 79), (3, 2, 76), (5, 1, 74), (6, 3, 71), (9, 3, 72)],
        &[(0, 3, 73), (3, 3, 76), (6, 3, 79), (9, 2, 73)],
        &[(0, 3, 81), (3, 2, 84), (5, 1, 86), (6, 3, 84), (9, 3, 81)],
        &[(0, 2, 83), (2, 1, 81), (3, 3, 79), (6, 3, 76), (9, 3, 74)],
        &[(0, 3, 76), (3, 3, 79), (6, 2, 83), (8, 1, 86), (9, 3, 84)],
        &[(0, 3, 82), (3, 3, 79), (6, 3, 76), (9, 3, 73)],
        &[(0, 2, 74), (2, 1, 77), (3, 3, 81), (6, 3, 84), (9, 3, 81)],
        &[(0, 3, 83), (3, 2, 81), (5, 1, 79), (6, 3, 77), (9, 3, 74)],
        &[(0, 3, 76), (3, 3, 79), (6, 3, 83), (9, 3, 86)],
        &[(0, 6, 84), (6, 3, 83), (9, 3, 79)],
        &[(0, 3, 69), (3, 3, 72), (6, 3, 76), (9, 3, 78)],
        &[(0, 2, 75), (2, 1, 78), (3, 3, 81), (6, 3, 72), (9, 3, 71)],
        &[(0, 3, 67), (3, 3, 71), (6, 2, 74), (8, 1, 78), (9, 3, 76)],
        &[(0, 3, 73), (3, 2, 79), (5, 1, 78), (6, 3, 76), (9, 3, 73)],
        &[(0, 3, 77), (3, 3, 81), (6, 3, 84), (9, 3, 88)],
        &[(0, 2, 83), (2, 1, 80), (3, 3, 77), (6, 3, 75), (9, 3, 74)],
        &[(0, 3, 76), (3, 3, 79), (6, 3, 83), (9, 3, 86)],
        &[(0, 3, 86), (3, 3, 83), (6, 3, 79), (9, 3, 72)],
    ];
    let mut events = Vec::new();
    for (bar, phrase) in phrases.iter().enumerate() {
        for (unit, duration, pitch) in *phrase {
            let velocity = if bar >= 16 { 84 } else { 78 };
            events.push(note(bar, *unit, *duration, *pitch, velocity)?);
        }
    }
    Ok(Pattern::from_events(events, "afterglow-melody"))
}

fn afterglow_drums() -> Result<Pattern<MidiEvent>, Box<dyn std::error::Error>> {
    let mut events = Vec::new();
    for bar in 0..BAR_COUNT {
        let start = i64::try_from(bar)? * BAR_TICKS;
        for (tick, velocity) in [
            (0, 48),
            (480, 44),
            (800, 38),
            (960, 50),
            (1_440, 44),
            (1_760, 40),
        ] {
            events.push(MidiEvent::new(start + tick, 110, 51, velocity, 9)?);
        }
        for tick in [480, 1_440] {
            events.push(MidiEvent::new(start + tick, 90, 44, 54, 9)?);
        }
        for (tick, velocity) in [(0, 26), (960, 22)] {
            events.push(MidiEvent::new(start + tick, 100, 36, velocity, 9)?);
        }
        let snare_tick = if bar % 4 == 3 { 1_280 } else { 1_120 };
        events.push(MidiEvent::new(start + snare_tick, 100, 37, 34, 9)?);
    }
    Ok(Pattern::from_events(events, "afterglow-drums"))
}

// ANCHOR: afterglow_ensemble
fn afterglow_ensemble() -> Result<Pattern<MidiEvent>, Box<dyn std::error::Error>> {
    let progression = afterglow_form()?;
    let keyboard = realize_afterglow_keyboard(&global_keyboard_plan(progression.clone())?)?;
    let bass = realize_walking_bass(&walking_figuration(&progression)?)?;
    let melody = afterglow_melody()?;
    let drums = afterglow_drums()?;

    assert_eq!(keyboard.voicings.len(), BAR_COUNT);
    assert!(keyboard.generated_candidates > BAR_COUNT);
    assert!(keyboard.evaluated_transitions > 0);
    Ok(keyboard.comping.merge(&bass).merge(&melody).merge(&drums))
}
// ANCHOR_END: afterglow_ensemble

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
    for (channel, preset) in [(0, "fm_epiano"), (1, "bass"), (2, "fm_epiano")] {
        synth
            .set_program(channel, preset)
            .map_err(|name| format!("missing built-in preset `{name}`"))?;
    }
    for (channel, gain, pan, reverb) in [
        (0, 0.34, -0.24, 0.18),
        (1, 0.36, 0.00, 0.05),
        (2, 0.40, 0.22, 0.24),
    ] {
        synth.set_patch_field(channel, PatchField::Gain, gain);
        synth.set_patch_field(channel, PatchField::Pan, pan);
        synth.set_patch_field(channel, PatchField::ReverbSend, reverb);
    }
    synth.set_patch_field(1, PatchField::Cutoff, 720.0);
    synth.set_patch_field(1, PatchField::AmpRelease, 0.16);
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
    let gain = if peak > 0.0 { 0.50 / peak } else { 1.0 };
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

// ANCHOR: afterglow_render
fn write_afterglow(wav_path: &Path, midi_path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let ensemble = afterglow_ensemble()?;
    let span_ticks = i64::try_from(BAR_COUNT)? * BAR_TICKS;
    render_synth(&ensemble, span_ticks, wav_path)?;
    write_midi(
        &ensemble,
        midi_path,
        BPM,
        PPQ,
        "afterglow",
        &[],
        Some(span_ticks),
    )?;
    Ok(())
}
// ANCHOR_END: afterglow_render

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
fn tonal_jazz_tutorial_sources_are_referenced_and_run() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut markdown = String::new();
    collect_markdown(
        &workspace.join("book/src/tutorials/17-tonal-jazz-keyboard"),
        &mut markdown,
    );
    for reference in [
        "examples/book/tonal-jazz-keyboard/01-three-changes.neu",
        "examples/book/tonal-jazz-keyboard/02-voice-the-cadence.neu",
        "examples/book/tonal-jazz-keyboard/03-add-walking-bass.neu",
        "examples/book/tonal-jazz-keyboard/04-add-melody.neu",
        "crates/neume-book-tests/tests/tonal_jazz_tutorial.rs",
        "write_tonal_jazz_study_artifacts -- --ignored",
    ] {
        assert!(
            markdown.contains(reference),
            "tutorial does not reference `{reference}`"
        );
    }

    let directory = tempfile::tempdir().unwrap();
    let wav = directory.path().join("afterglow.wav");
    let midi = directory.path().join("afterglow.mid");
    write_afterglow(&wav, &midi).unwrap();
    assert!(wav.metadata().unwrap().len() > 20_000_000);
    assert!(midi.metadata().unwrap().len() > 5_000);
    let reader = hound::WavReader::open(wav).unwrap();
    assert_eq!(reader.spec().sample_rate, SAMPLE_RATE);
    assert_eq!(reader.spec().channels, 2);
}

#[test]
#[ignore = "writes the tutorial audio and MIDI artifacts on explicit request"]
fn write_tonal_jazz_study_artifacts() {
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let directory = workspace.join("target/book");
    std::fs::create_dir_all(&directory).unwrap();
    let wav = directory.join("afterglow.wav");
    let midi = directory.join("afterglow.mid");
    write_afterglow(&wav, &midi).unwrap();
    println!("wrote {}", wav.display());
    println!("wrote {}", midi.display());
}
