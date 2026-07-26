//! Executable contracts for the cyclic/interlocking ensemble mdBook tutorial.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use neume_cat::instances::ensemble_operad::EnsembleOp;
use neume_core::{CycleForm, Event, MidiEvent, Pattern, StrokeClass};
use neume_cyclic::{
    BoundaryStroke, ComplementaryRole, CycleHierarchy, CycleSection, CyclicEnsemblePlan,
    CyclicRealization, DensityLevel, realize,
};
use neume_output::write_midi;
use neume_synth::{DefaultSynth, TuningTable};

const PPQ: u32 = 480;
const BPM: f64 = 96.0;
const SAMPLE_RATE: u32 = 48_000;
const TAIL_SECONDS: f64 = 4.0;
const TUTORIAL_ANCHORS: &[&str] = &[
    "bronze_cycle",
    "flower_hierarchy",
    "complementary_roles",
    "global_realization",
    "bronze_render",
];

// ANCHOR: bronze_cycle
fn bronze_cycle() -> Result<(CycleForm, Pattern<MidiEvent>), Box<dyn std::error::Error>> {
    // Sixteen eighth-beat pulses, grouped into two equal halves.
    let cycle = CycleForm::new(
        120,
        vec![8, 8],
        0,
        vec![StrokeClass::Anchor, StrokeClass::Stressed],
    )?;
    let contour = [
        69, 71, 70, 73, 71, 74, 73, 70, 71, 73, 74, 76, 74, 73, 71, 70,
    ];
    let source = Pattern::from_events(
        contour
            .into_iter()
            .enumerate()
            .map(|(phase, pitch)| {
                MidiEvent::new(
                    i64::try_from(phase).expect("sixteen phases fit i64") * 120,
                    92,
                    pitch,
                    96,
                    0,
                )
            })
            .collect::<Result<Vec<_>, _>>()?,
        "bronze-flower-source",
    );
    assert_eq!(cycle.pulse_count(), 16);
    assert_eq!(cycle.anchor(), 0);
    assert_eq!(source.len(), 16);
    Ok((cycle, source))
}
// ANCHOR_END: bronze_cycle

// ANCHOR: flower_hierarchy
fn flower_hierarchy() -> Result<CycleHierarchy, Box<dyn std::error::Error>> {
    let opening = CycleHierarchy::sections(
        "opening",
        vec![CycleSection::new(
            "emergence",
            3,
            DensityLevel::new("half-density", 1, 2)?,
        )?],
    )?;
    let center = CycleHierarchy::sections(
        "center",
        vec![CycleSection::new("full-interlock", 6, DensityLevel::one())?],
    )?;
    let return_ = CycleHierarchy::sections(
        "return",
        vec![CycleSection::new(
            "release",
            3,
            DensityLevel::new("half-density", 1, 2)?,
        )?],
    )?;
    let form = CycleHierarchy::branch("bronze-flower", vec![opening, center, return_])?;
    assert_eq!(form.total_cycles()?, 12);
    assert_eq!(
        form.ordered_sections()
            .iter()
            .map(|section| section.name())
            .collect::<Vec<_>>(),
        ["emergence", "full-interlock", "release"]
    );
    Ok(form)
}
// ANCHOR_END: flower_hierarchy

// ANCHOR: complementary_roles
fn bronze_flower_plan() -> Result<CyclicEnsemblePlan, Box<dyn std::error::Error>> {
    let (cycle, source) = bronze_cycle()?;
    let kotekan = EnsembleOp::scheme("kotekan", ["polos", "sangsih"])?;
    let plan = CyclicEnsemblePlan::builder(cycle, source)
        .form(flower_hierarchy()?)
        .roles(
            kotekan,
            vec![
                ComplementaryRole::with_velocity_ratio(
                    "polos",
                    [0, 2, 4, 6, 8, 10, 12, 14],
                    0,
                    9,
                    10,
                )?,
                ComplementaryRole::new("sangsih", [1, 3, 5, 7, 9, 11, 13, 15], 2)?,
            ],
        )
        .boundary(vec![
            BoundaryStroke::new("cycle-gong", 0, 2, 112, 62, 4)?,
            BoundaryStroke::new("midpoint-marker", 8, 1, 78, 66, 5)?,
        ])
        .build()?;
    assert_eq!(plan.role_operation().role_paths(), ["polos", "sangsih"]);
    assert_eq!(plan.span_ticks()?, 23_040);
    Ok(plan)
}
// ANCHOR_END: complementary_roles

// ANCHOR: global_realization
fn realized_flower() -> Result<CyclicRealization, Box<dyn std::error::Error>> {
    let plan = bronze_flower_plan()?;
    let realized = realize(&plan, 0xB401_1501)?;

    assert_eq!(realized.role_patterns().len(), 2);
    assert_eq!(realized.punctuation().len(), 24);
    assert_eq!(realized.structural().assignments().len(), 4);
    assert_eq!(realized.structural().correspondence().branches().len(), 4);
    for (name, pattern) in realized.role_patterns() {
        assert!(
            !pattern.is_empty(),
            "{name} must receive complementary events"
        );
    }
    Ok(realized)
}
// ANCHOR_END: global_realization

fn repeated_core(
    plan: &CyclicEnsemblePlan,
) -> Result<Pattern<MidiEvent>, Box<dyn std::error::Error>> {
    let cycle_ticks = plan.cycle().cycle_ticks();
    let one_cycle = Pattern::from_events(
        [(0, 69), (4, 71), (8, 74), (12, 70)]
            .into_iter()
            .map(|(phase, pitch)| MidiEvent::new(i64::from(phase) * 120, 420, pitch, 72, 6))
            .collect::<Result<Vec<_>, _>>()?,
        "slower-core",
    );
    Ok(one_cycle.repeat(plan.form().total_cycles()?, cycle_ticks))
}

fn paired_target(
    plan: &CyclicEnsemblePlan,
    realized: &CyclicRealization,
) -> Result<Pattern<MidiEvent>, Box<dyn std::error::Error>> {
    let mut ensemble = realized.punctuation().clone();
    for (_, role) in realized.role_patterns() {
        ensemble = ensemble.merge(role);
        let partner = role.map(|event| {
            event
                .with_channel(event.channel().saturating_add(1))
                .with_velocity(event.velocity().saturating_sub(8))
        });
        ensemble = ensemble.merge(&partner);
    }
    Ok(ensemble.merge(&repeated_core(plan)?))
}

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
    for (channel, preset) in [
        (0, "fm_bell"),
        (1, "fm_bell"),
        (2, "glass_bell"),
        (3, "glass_bell"),
        (4, "fm_bell_chain"),
        (5, "bell"),
        (6, "evolving_bell"),
    ] {
        synth
            .set_program(channel, preset)
            .map_err(|name| format!("missing built-in preset `{name}`"))?;
    }

    // One representative pelog table becomes two setup-time target tunings.
    // Their seven-hertz split is exact only at the reference key; this is an
    // audible electronic approximation, not a model of a tuned gamelan set.
    let mut lower = TuningTable::pelog().with_name("pelog-electronic-lower");
    lower.base_hz = 436.5;
    let mut upper = TuningTable::pelog().with_name("pelog-electronic-upper");
    upper.base_hz = 443.5;
    for channel in [0, 2] {
        synth.set_channel_tuning(channel, Some(Arc::new(lower.clone())));
    }
    for channel in [1, 3] {
        synth.set_channel_tuning(channel, Some(Arc::new(upper.clone())));
    }
    let center = Arc::new(TuningTable::pelog().with_name("pelog-electronic-center"));
    for channel in [4, 5, 6] {
        synth.set_channel_tuning(channel, Some(center.clone()));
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

fn render_built_in_synth(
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
    let gain = if peak > 0.0 { 0.55 / peak } else { 1.0 };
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

// ANCHOR: bronze_render
fn write_bronze_flower(
    wav_path: &Path,
    midi_path: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let plan = bronze_flower_plan()?;
    let realized = realize(&plan, 0xB401_1501)?;
    let target = paired_target(&plan, &realized)?;

    render_built_in_synth(&target, plan.span_ticks()?, wav_path)?;
    write_midi(
        &target,
        midi_path,
        BPM,
        PPQ,
        "bronze-flower",
        &[],
        Some(plan.span_ticks()?),
    )?;
    Ok(())
}
// ANCHOR_END: bronze_render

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
fn cyclic_interlocking_tutorial_snippets_are_included_and_run() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut markdown = String::new();
    collect_markdown(
        &workspace.join("book/src/tutorials/16-cyclic-interlocking"),
        &mut markdown,
    );
    for anchor in TUTORIAL_ANCHORS {
        let include = format!("cyclic_interlocking_tutorial.rs:{anchor}}}}}");
        assert!(
            markdown.contains(&include),
            "missing include for `{anchor}`"
        );
    }

    let realized = realized_flower().unwrap();
    assert_eq!(realized.combined().len(), 168);

    let directory = tempfile::tempdir().unwrap();
    let wav = directory.path().join("bronze-flower.wav");
    let midi = directory.path().join("bronze-flower.mid");
    write_bronze_flower(&wav, &midi).unwrap();
    assert!(wav.metadata().unwrap().len() > 10_000_000);
    assert!(midi.metadata().unwrap().len() > 1_000);
    let reader = hound::WavReader::open(wav).unwrap();
    assert_eq!(reader.spec().sample_rate, SAMPLE_RATE);
    assert_eq!(reader.spec().channels, 2);
}

#[test]
#[ignore = "writes the tutorial audio and MIDI artifacts on explicit request"]
fn write_cyclic_interlocking_study_artifacts() {
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let directory = workspace.join("target/book");
    std::fs::create_dir_all(&directory).unwrap();
    let wav = directory.join("bronze-flower.wav");
    let midi = directory.join("bronze-flower.mid");
    write_bronze_flower(&wav, &midi).unwrap();
    println!("wrote {}", wav.display());
    println!("wrote {}", midi.display());
}
