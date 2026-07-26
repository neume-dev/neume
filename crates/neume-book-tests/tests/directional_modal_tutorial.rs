//! Executable contracts for the directional modal/melodic mdBook tutorial.

use std::f64::consts::TAU;
use std::path::{Path, PathBuf};

use neume_modal::{
    MelodicPosition, MelodicRoute, PoleFunction, analyze_route, decode_route, pedagogical_yaman,
    pedagogical_yaman_opening,
};
use neume_structure::{
    AnalysisStatus, DeterministicSeedPath, ModelContextRequirements, ModelRef, MusicalContext,
    TemporalContext, TheoryRef,
};

const SAMPLE_RATE: u32 = 48_000;
const SA_HZ: f64 = 146.832_383_958_703_8;
const TUTORIAL_ANCHORS: &[&str] = &[
    "yaman_framework",
    "yaman_route",
    "yaman_structure",
    "yaman_render",
];

// ANCHOR: yaman_framework
fn inspect_yaman_framework() {
    let framework = pedagogical_yaman().unwrap();

    assert_eq!(framework.ascent(), &[0, 4, 7, 11, 13, 17, 20]);
    assert_eq!(framework.descent(), &[0, 4, 7, 11, 13, 17, 20]);
    assert_eq!(
        framework.pole("Ga").unwrap().function,
        PoleFunction::Primary
    );
    assert_eq!(
        framework.pole("Ni").unwrap().function,
        PoleFunction::Secondary
    );
    assert_eq!(framework.gesture("n.R.G").unwrap().intervals, [6, 3]);
    assert_eq!(framework.cadence("return.to.Sa").unwrap().final_pole, "Sa");

    // The framework reuses and certifies the existing directed sub-GIS.
    framework
        .directed_sub_gis()
        .unwrap()
        .certify(framework.name())
        .unwrap();
}
// ANCHOR_END: yaman_framework

// ANCHOR: yaman_route
fn validated_opening() -> MelodicRoute {
    let framework = pedagogical_yaman().unwrap();
    let route = pedagogical_yaman_opening().unwrap();

    assert!(framework.diagnose(&route).is_empty());
    assert_eq!(route.movements.len(), 6);
    assert_eq!(route.positions().count(), 16);
    route
}
// ANCHOR_END: yaman_route

fn tutorial_context() -> MusicalContext {
    let theory = TheoryRef::new("directional_melodic", "1").unwrap();
    let model = ModelRef::new(
        &theory,
        "pedagogical_yaman",
        "1",
        ModelContextRequirements::new(),
    )
    .unwrap();
    MusicalContext::builder(
        theory,
        model,
        TemporalContext::Free,
        DeterministicSeedPath::root(1_501),
    )
    .build()
    .unwrap()
}

// ANCHOR: yaman_structure
fn project_and_analyze(route: &MelodicRoute) {
    let framework = pedagogical_yaman().unwrap();
    let analyzed = analyze_route(&tutorial_context(), &framework, route).unwrap();

    assert!(analyzed.diagnostics().is_empty());
    assert_eq!(analyzed.analysis().status(), AnalysisStatus::Prescriptive);
    assert_eq!(
        analyzed.projection().movement_regions().len(),
        route.movements.len()
    );
    assert_eq!(
        analyzed.projection().diagram().relations().count(),
        route.movements.len() - 1
    );
    assert_eq!(
        decode_route(analyzed.projection().diagram()).unwrap(),
        *route
    );
}
// ANCHOR_END: yaman_structure

#[derive(Clone, Copy, Debug)]
struct StudyNote {
    position: MelodicPosition,
    start: f64,
    duration: f64,
    glide: f64,
    amplitude: f64,
}

fn schedule(route: &MelodicRoute) -> Vec<StudyNote> {
    // Target-specific durations: long arrivals on Ga, Ni, and final Sa,
    // separated by enough air that movement boundaries remain audible.
    const DURATIONS: &[&[f64]] = &[
        &[3.8],
        &[1.5, 1.7, 3.8],
        &[3.5, 1.8, 4.0],
        &[2.0, 2.4, 4.0],
        &[2.8, 3.1, 3.0],
        &[1.8, 1.9, 5.4],
    ];
    assert_eq!(route.movements.len(), DURATIONS.len());

    let mut time = 1.5;
    let mut notes = Vec::new();
    for (movement_index, (movement, durations)) in route.movements.iter().zip(DURATIONS).enumerate()
    {
        assert_eq!(movement.positions.len(), durations.len());
        for (position_index, (&position, &duration)) in
            movement.positions.iter().zip(*durations).enumerate()
        {
            let structurally_emphasized = matches!(position.degree, 0 | 7 | 20);
            let glide = match (movement_index, position_index) {
                (1 | 5, 1) => 0.72,
                (2, 1 | 2) => 0.46,
                (4, _) => 0.34,
                _ => 0.18,
            };
            notes.push(StudyNote {
                position,
                start: time,
                duration,
                glide,
                amplitude: if structurally_emphasized { 1.0 } else { 0.78 },
            });
            time += duration;
        }
        time += 0.55;
    }
    notes
}

fn position_frequency(position: MelodicPosition) -> f64 {
    let steps = i32::from(position.register) * 22 + position.degree as i32;
    SA_HZ * 2.0_f64.powf(f64::from(steps) / 22.0)
}

fn smoothstep(value: f64) -> f64 {
    let clamped = value.clamp(0.0, 1.0);
    clamped * clamped * (3.0 - 2.0 * clamped)
}

fn melody_sample(notes: &[StudyNote], seconds: f64, phase: &mut f64) -> f64 {
    let Some((index, note)) = notes
        .iter()
        .enumerate()
        .find(|(_, note)| seconds >= note.start && seconds < note.start + note.duration)
    else {
        return 0.0;
    };
    let local = seconds - note.start;
    let attack = smoothstep(local / 0.16);
    let release = smoothstep((note.duration - local) / 0.42);
    let target = position_frequency(note.position);
    let source = index.checked_sub(1).map_or(target, |previous| {
        position_frequency(notes[previous].position)
    });
    let glide = smoothstep(local / note.glide);
    let frequency = source * (target / source).powf(glide);
    let settled = smoothstep((local - 0.55) / 0.8);
    let vibrato_cents = 7.0 * settled * (TAU * 4.7 * seconds).sin();
    let frequency = frequency * 2.0_f64.powf(vibrato_cents / 1_200.0);
    *phase = (*phase + TAU * frequency / f64::from(SAMPLE_RATE)) % TAU;
    let tone =
        0.82 * phase.sin() + 0.19 * (2.0 * *phase + 0.2).sin() + 0.07 * (3.0 * *phase + 0.7).sin();
    tone * attack * release * note.amplitude
}

fn plucked_drone_string(seconds: f64, frequency: f64, offset: f64) -> f64 {
    const CYCLE: f64 = 3.6;
    let local = (seconds - offset).rem_euclid(CYCLE);
    let envelope = smoothstep(local / 0.025) * (-local / 2.35).exp();
    let phase = TAU * frequency * seconds;
    let bridge = 0.72 * phase.sin()
        + 0.34 * (2.0 * phase + 0.4).sin()
        + 0.19 * (3.0 * phase + 0.9).sin()
        + 0.11 * (4.0 * phase + 1.4).sin()
        + 0.06 * (5.0 * phase + 1.8).sin();
    bridge * envelope
}

fn drone_sample(seconds: f64) -> (f64, f64) {
    let sa = SA_HZ;
    let pa = position_frequency(MelodicPosition::new(13, 0));
    let high_sa = 2.0 * sa;
    let low_sa = 0.5 * sa;
    let left = 0.60 * plucked_drone_string(seconds, low_sa, 0.0)
        + 0.42 * plucked_drone_string(seconds, sa, 1.8)
        + 0.30 * plucked_drone_string(seconds, high_sa, 0.9);
    let right = 0.54 * plucked_drone_string(seconds, low_sa, 0.05)
        + 0.40 * plucked_drone_string(seconds, sa, 1.85)
        + 0.34 * plucked_drone_string(seconds, pa, 2.7);
    (left, right)
}

fn render_study(route: &MelodicRoute, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let notes = schedule(route);
    assert_eq!(notes.len(), route.positions().count());
    let duration = notes
        .last()
        .map(|note| note.start + note.duration + 2.2)
        .unwrap();
    let frame_count = (duration * f64::from(SAMPLE_RATE)).ceil() as usize;
    let mut stereo = Vec::with_capacity(frame_count * 2);
    let mut melody_phase = 0.0;

    for frame in 0..frame_count {
        let seconds = frame as f64 / f64::from(SAMPLE_RATE);
        let melody = melody_sample(&notes, seconds, &mut melody_phase);
        let (drone_left, drone_right) = drone_sample(seconds);
        let entrance = smoothstep(seconds / 1.2);
        let exit = smoothstep((duration - seconds) / 1.6);
        stereo.push(((0.43 * melody + 0.20 * drone_left) * entrance * exit) as f32);
        stereo.push(((0.50 * melody + 0.20 * drone_right) * entrance * exit) as f32);
    }

    let peak = stereo.iter().copied().map(f32::abs).fold(0.0_f32, f32::max);
    let gain = if peak > 0.0 { 0.42 / peak } else { 1.0 };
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

// ANCHOR: yaman_render
fn write_directional_study(path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    inspect_yaman_framework();
    let route = validated_opening();
    project_and_analyze(&route);
    render_study(&route, path)
}
// ANCHOR_END: yaman_render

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
fn directional_modal_tutorial_snippets_are_included_and_run() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut markdown = String::new();
    collect_markdown(
        &workspace.join("book/src/tutorials/15-directional-yaman"),
        &mut markdown,
    );
    for anchor in TUTORIAL_ANCHORS {
        let include = format!("directional_modal_tutorial.rs:{anchor}}}}}");
        assert!(
            markdown.contains(&include),
            "missing include for `{anchor}`"
        );
    }

    let directory = tempfile::tempdir().unwrap();
    let wav = directory.path().join("directional-yaman-study.wav");
    write_directional_study(&wav).unwrap();
    assert!(wav.metadata().unwrap().len() > 10_000_000);
    let reader = hound::WavReader::open(wav).unwrap();
    assert_eq!(reader.spec().sample_rate, SAMPLE_RATE);
    assert_eq!(reader.spec().channels, 2);
}

#[test]
#[ignore = "writes the tutorial listening artifact on explicit request"]
fn write_directional_modal_study_artifact() {
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let directory = workspace.join("target/book");
    std::fs::create_dir_all(&directory).unwrap();
    let wav = directory.join("directional-yaman-study.wav");
    write_directional_study(&wav).unwrap();
    println!("wrote {}", wav.display());
}
