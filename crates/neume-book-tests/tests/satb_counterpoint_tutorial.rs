//! Executable contracts for the SATB counterpoint mdBook tutorial.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use neume_core::{Event, MidiEvent, Pattern};
use neume_dsl::{denote::denote, elaborate, parse, unparse};
use neume_output::write_midi;
use neume_synth::DefaultSynth;
use neume_synth::patch::PatchField;

const PPQ: u32 = 480;
const FRAME_TICKS: i64 = 960;
const BPM: f64 = 72.0;
const SAMPLE_RATE: u32 = 48_000;
const TAIL_SECONDS: f64 = 3.0;
const FRAME_COUNT: usize = 16;
const CANTICLE_SOURCE: &str =
    include_str!("../../../examples/book/satb-counterpoint/evening-canticle.neu");
const DSL_TUTORIAL_ANCHORS: &[&str] = &[
    "canticle_frames",
    "canticle_authorship",
    "canticle_realization",
];
const RUST_TUTORIAL_ANCHORS: &[&str] = &["canticle_target", "canticle_render"];

struct SatbRealization {
    pattern: Pattern<MidiEvent>,
    selected_notes: Vec<[u8; 4]>,
}

fn realize_evening_canticle() -> Result<SatbRealization, Box<dyn std::error::Error>> {
    let program = parse(CANTICLE_SOURCE)?;
    let root = neume_cli::composition::standard()?;
    let expanded = elaborate(&program, root.packages())
        .map_err(|diagnostics| format!("counterpoint elaboration failed: {diagnostics:#?}"))?;
    assert!(
        expanded
            .canonical()
            .contains("neume.counterpoint.transform.transpose")
    );
    assert!(!denote(&program)?.vertices.is_empty());
    let formatted = unparse(&program);
    assert_eq!(formatted, unparse(&parse(&formatted)?));

    let schedule = root.schedule(&program)?;
    let materialization = &schedule.materializations["realized"];
    assert_eq!(materialization.segments().len(), FRAME_COUNT);
    for segment in materialization.segments() {
        let selected = segment.plan().realization();
        assert_eq!(selected.traces().len(), 4);
        assert_eq!(
            selected.provenance().package().key(),
            "org.neume.traditions.counterpoint"
        );
        assert_eq!(selected.correspondence().branches().len(), 4);
    }

    let pattern = schedule.voices["ensemble"].clone();
    assert_eq!(pattern.len(), FRAME_COUNT * 4);
    assert_eq!(
        pattern
            .events()
            .iter()
            .map(MidiEvent::channel)
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([0, 1, 2, 3])
    );
    let mut frames = BTreeMap::<i64, [Option<u8>; 4]>::new();
    for event in pattern.events() {
        let channel = usize::from(event.channel());
        if channel < 4 {
            frames.entry(event.start_tick()).or_default()[channel] = Some(event.pitch());
        }
    }
    let selected_notes = frames
        .into_values()
        .map(|frame| {
            Ok([
                frame[0].ok_or("missing bass")?,
                frame[1].ok_or("missing tenor")?,
                frame[2].ok_or("missing alto")?,
                frame[3].ok_or("missing soprano")?,
            ])
        })
        .collect::<Result<Vec<_>, Box<dyn std::error::Error>>>()?;
    Ok(SatbRealization {
        pattern,
        selected_notes,
    })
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
                7 => 840,
                15 => 1_920,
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
fn satb_counterpoint_tutorial_source_is_included_and_runs() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut markdown = String::new();
    collect_markdown(
        &workspace.join("book/src/tutorials/18-satb-counterpoint"),
        &mut markdown,
    );
    for anchor in DSL_TUTORIAL_ANCHORS {
        let include = format!("evening-canticle.neu:{anchor}}}}}");
        assert!(
            markdown.contains(&include),
            "missing include for `{anchor}`"
        );
    }
    for anchor in RUST_TUTORIAL_ANCHORS {
        let include = format!("satb_counterpoint_tutorial.rs:{anchor}}}}}");
        assert!(
            markdown.contains(&include),
            "missing include for `{anchor}`"
        );
    }

    let realization = evening_canticle_target().unwrap();
    assert_eq!(realization.pattern.len(), FRAME_COUNT * 4);
    assert_eq!(realization.selected_notes.len(), FRAME_COUNT);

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
