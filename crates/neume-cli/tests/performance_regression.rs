//! Release-mode wall-clock regression classes for the main composition path.
//!
//! Run with:
//! `cargo test --release -p neume-cli --test performance_regression -- --ignored --nocapture`
//!
//! Deterministic allocation and capacity contracts live in
//! `performance_invariants.rs`. Keeping them separate prevents machine load
//! from obscuring real-time safety regressions.

use std::fmt::Write as _;
use std::hint::black_box;
use std::time::{Duration, Instant};

use neume_cat::Operad;
use neume_cat::instances::ensemble_operad::{EnsembleOp, EnsembleOperad};
use neume_core::{CycleForm, MidiEvent, Pattern, StrokeClass};
use neume_cyclic::{
    BoundaryStroke, ComplementaryRole, CycleHierarchy, CycleSection, CyclicEnsemblePlan,
    DensityLevel,
};
use neume_engine::{Destination, DispatchedEvent, SchedEvent, Transport};
use neume_foreign::{IncrementalForeignDocument, Language};
use neume_live::runtime::render_offline;
use neume_live::{
    ArrangementSection, Clip, LaunchQuantize, LivePlugins, LiveRevisionClassification,
    LiveRevisionPercentiles, LiveRevisionTiming, LiveRevisionTimingSummary, RuntimeOptions,
    Session, Track,
};
use neume_package::{
    PackageContract, PackageDefinition, PackageId, PackageRegistry, PackageVersion, RegistryId,
};
use neume_rt::Engine;
use neume_synth::DefaultSynth;

const SAMPLE_RATE: u32 = 48_000;
const BLOCK_FRAMES: u32 = 256;
const SAMPLES: usize = 31;
const WARMUPS: usize = 5;

#[derive(Clone, Copy, Debug)]
struct Timing {
    median: Duration,
    p95: Duration,
    max: Duration,
}

fn measure(mut workload: impl FnMut()) -> Timing {
    for _ in 0..WARMUPS {
        workload();
    }
    let mut samples = Vec::with_capacity(SAMPLES);
    for _ in 0..SAMPLES {
        let started = Instant::now();
        workload();
        samples.push(started.elapsed());
    }
    samples.sort_unstable();
    Timing {
        median: samples[SAMPLES / 2],
        p95: samples[(SAMPLES * 95).div_ceil(100) - 1],
        max: samples[SAMPLES - 1],
    }
}

fn assert_budget(class: &str, timing: Timing, p95_budget: Duration) {
    eprintln!(
        "{class}: median {:?}, p95 {:?}, max {:?}, p95 budget {:?}",
        timing.median, timing.p95, timing.max, p95_budget
    );
    assert!(
        timing.p95 <= p95_budget,
        "{class} p95 {:?} exceeded explicit budget {:?}",
        timing.p95,
        p95_budget
    );
}

fn schedule_fixture() -> neume_dsl::Program {
    let mut voices = String::new();
    for index in 0..24 {
        writeln!(
            voices,
            "voice v{index} on ensemble = \"60 62 64 67 69 67 64 62\""
        )
        .unwrap();
    }
    let voice_names = (0..24)
        .map(|index| format!("v{index}"))
        .collect::<Vec<_>>()
        .join(", ");
    let source = format!(
        "@bpm 120\n@meter 4/4\nbus ensemble : synth 'default'\n\
         {voices}\nsection 'form' bars 0..32 voices [{voice_names}]\n"
    );
    neume_dsl::parse(&source).expect("performance schedule fixture parses")
}

fn package_fixture() -> (neume_package::RegistrySnapshot, Vec<PackageId>) {
    let mut registry =
        PackageRegistry::new(RegistryId::new("performance.registry").expect("valid registry id"));
    let mut ids = Vec::with_capacity(128);
    for index in 0..128 {
        let id =
            PackageId::new(format!("org.neume.performance-{index}")).expect("valid package id");
        registry
            .register(PackageDefinition::new(PackageContract::new(
                id.clone(),
                PackageVersion::new(1, 0, 0),
                "bounded package-resolution fixture",
            )))
            .expect("independent package registers");
        ids.push(id);
    }
    (registry.snapshot(), ids)
}

fn cyclic_fixture() -> CyclicEnsemblePlan {
    let cycle = CycleForm::new(
        120,
        vec![4, 4],
        0,
        vec![StrokeClass::Anchor, StrokeClass::Stressed],
    )
    .expect("valid cycle");
    let source = Pattern::from_events(
        [60, 64, 62, 67, 65, 69, 67, 62]
            .into_iter()
            .enumerate()
            .map(|(phase, pitch)| {
                MidiEvent::new(i64::try_from(phase).unwrap() * 120, 90, pitch, 92, 0).unwrap()
            }),
        "performance-cycle",
    );
    let pair = EnsembleOp::scheme("register_pair", ["low", "high"]).unwrap();
    let hands = EnsembleOp::scheme("interlock_pair", ["first", "second"]).unwrap();
    let role_tree = EnsembleOperad::compose(&pair, &[hands.clone(), hands]);
    let roles = vec![
        ComplementaryRole::with_velocity_ratio("low.first", [0, 4], 0, 4, 5).unwrap(),
        ComplementaryRole::with_velocity_ratio("low.second", [1, 5], 1, 4, 5).unwrap(),
        ComplementaryRole::new("high.first", [2, 6], 2).unwrap(),
        ComplementaryRole::new("high.second", [3, 7], 3).unwrap(),
    ];
    let boundary = vec![
        BoundaryStroke::new("cycle_anchor", 0, 2, 108, 36, 9).unwrap(),
        BoundaryStroke::new("half_cycle", 4, 1, 82, 39, 9).unwrap(),
    ];
    let form = CycleHierarchy::branch(
        "five-cycle arc",
        vec![
            CycleHierarchy::sections(
                "opening",
                vec![
                    CycleSection::new("space", 2, DensityLevel::new("half", 1, 2).unwrap())
                        .unwrap(),
                ],
            )
            .unwrap(),
            CycleHierarchy::sections(
                "center",
                vec![CycleSection::new("flower", 2, DensityLevel::one()).unwrap()],
            )
            .unwrap(),
            CycleHierarchy::sections(
                "return",
                vec![
                    CycleSection::new("release", 1, DensityLevel::new("half", 1, 2).unwrap())
                        .unwrap(),
                ],
            )
            .unwrap(),
        ],
    )
    .unwrap();
    CyclicEnsemblePlan::builder(cycle, source)
        .form(form)
        .roles(role_tree, roles)
        .boundary(boundary)
        .build()
        .expect("valid cyclic plan")
}

const TIDAL_A: &str = concat!(
    "p \"kick\" $ s \"bd sd bd sd\"\n",
    "p \"hat\" $ s \"hh ~ hh ~\"\n",
    "p \"perc\" $ s \"cp ~ rs ~\"\n",
    "p \"bass\" $ n \"c2 e2 g2 e2\"\n",
);
const TIDAL_B: &str = concat!(
    "p \"kick\" $ s \"bd hh bd sd\"\n",
    "p \"hat\" $ s \"hh ~ hh ~\"\n",
    "p \"perc\" $ s \"cp ~ rs ~\"\n",
    "p \"bass\" $ n \"c2 e2 g2 e2\"\n",
);

fn audio_session() -> Session {
    let samples = (0..12_000)
        .map(|frame| {
            ((frame as f32 / SAMPLE_RATE as f32) * 220.0 * std::f32::consts::TAU).sin() * 0.4
        })
        .collect();
    let mut session = Session::new("performance-render");
    session.launch_quantize = LaunchQuantize::None;
    session.add_scene("A");
    let mut track = Track::audio("take", 0);
    track.clip_slots = vec![Some(Clip::Audio {
        name: "take".into(),
        samples,
        channels: 1,
        sample_rate: SAMPLE_RATE,
        warp: false,
        looping: true,
        path: None,
    })];
    session.add_track(track);
    session.arrangement.push(ArrangementSection {
        name: "render".into(),
        start_bar: 0,
        end_bar: 8,
        scene_index: 0,
        strategy: String::new(),
        scene_tag: String::new(),
        intensity: None,
        click: None,
    });
    session
}

fn live_edit_source(edited_pitch: u8) -> String {
    let mut voices = String::new();
    for index in 0..24 {
        let pitch = if index == 23 {
            edited_pitch
        } else {
            60 + index % 8
        };
        writeln!(
            voices,
            "voice v{index} on ensemble = \"{pitch} 62 64 67 69 67 64 62\""
        )
        .unwrap();
    }
    format!("@bpm 120\nbus ensemble : synth 'default'\n{voices}")
}

#[test]
fn deterministic_live_revision_fixture_reports_p50_p95_and_phases() {
    let mut snapshots = Vec::new();
    for index in 1..=20 {
        let timing = LiveRevisionTiming::begin();
        let parse = Duration::from_millis(index);
        let schedule = parse + Duration::from_millis(1);
        let prepared = schedule + Duration::from_millis(2);
        let admitted = prepared + Duration::from_millis(3);
        let committed = admitted + Duration::from_millis(4);
        assert!(timing.record_parse_complete_at(parse));
        assert!(timing.record_schedule_complete_at(schedule));
        assert!(timing.record_delta_prepared_at(prepared));
        assert!(timing.record_admitted_at(LiveRevisionClassification::Sparse, admitted));
        assert!(timing.record_boundary_committed_at(committed));
        snapshots.push(timing.snapshot().expect("fixture is classified"));
    }

    let summary = LiveRevisionTimingSummary::from_snapshots(&snapshots);
    assert_eq!(summary.samples, 20);
    assert_eq!(summary.sparse, 20);
    assert_eq!(
        summary.total,
        Some(LiveRevisionPercentiles {
            p50: Duration::from_millis(20),
            p95: Duration::from_millis(29),
        })
    );
    assert_eq!(summary.phases.parse.unwrap().p50, Duration::from_millis(10));
    assert_eq!(
        summary.phases.schedule.unwrap().p95,
        Duration::from_millis(1)
    );
    assert_eq!(
        summary.phases.delta_preparation.unwrap().p95,
        Duration::from_millis(2)
    );
    assert_eq!(
        summary.phases.admission.unwrap().p95,
        Duration::from_millis(3)
    );
    assert_eq!(
        summary.phases.boundary_commit.unwrap().p95,
        Duration::from_millis(4)
    );
}

#[test]
#[ignore = "release-mode wall-clock thresholds; run explicitly in performance CI"]
fn stable_performance_classes_stay_within_explicit_budgets() {
    let program = schedule_fixture();
    let schedule = measure(|| {
        black_box(neume_dsl::schedule(black_box(&program)).expect("fixture schedules"));
    });
    assert_budget(
        "schedule.medium-24-voice",
        schedule,
        Duration::from_millis(50),
    );

    let (registry, package_ids) = package_fixture();
    let resolution = measure(|| {
        for id in &package_ids {
            black_box(registry.package(black_box(id)).expect("registered package"));
        }
    });
    assert_budget(
        "package-resolution.exact-128",
        resolution,
        Duration::from_millis(2),
    );

    let cyclic = cyclic_fixture();
    let mut seed = 1_u64;
    let realization = measure(|| {
        black_box(neume_cyclic::realize(black_box(&cyclic), seed).expect("fixture realizes"));
        seed = seed.wrapping_add(1);
    });
    assert_budget(
        "realization.cyclic-five-cycle",
        realization,
        Duration::from_millis(50),
    );

    let old_source = live_edit_source(60);
    let old_program = neume_dsl::parse(&old_source).expect("old live-edit fixture parses");
    let old_schedule = neume_standard::schedule(&old_program).expect("old fixture schedules");
    let old_session = neume_live::from_program_with_scheduler(
        &old_program,
        "performance-live-edit",
        neume_standard::schedule,
    )
    .expect("old fixture becomes a session");
    let edited_source = live_edit_source(71);
    let mut live_revision_samples = Vec::with_capacity(SAMPLES);
    for sample in 0..(WARMUPS + SAMPLES) {
        let timing = LiveRevisionTiming::begin();
        let program = neume_dsl::parse(black_box(&edited_source)).expect("edit parses");
        assert!(timing.record_parse_complete_now());
        let schedule = neume_standard::schedule(black_box(&program)).expect("edit schedules");
        assert!(timing.record_schedule_complete_now());
        let session = neume_live::from_program_with_scheduler(
            &program,
            "performance-live-edit",
            neume_standard::schedule,
        )
        .expect("edit becomes a session");
        let delta = neume_live::diff_schedules(&old_schedule, &schedule);
        assert_eq!(delta.changed_voices().count(), 1);
        assert!(neume_live::swap::session_matches_delta(
            &old_session,
            &session,
            &delta,
        ));
        assert!(timing.record_delta_prepared_now());
        assert!(timing.record_admitted_now(LiveRevisionClassification::Sparse));
        if sample >= WARMUPS {
            live_revision_samples.push(timing.snapshot().expect("sample is classified"));
        }
    }
    let live_revision = LiveRevisionTimingSummary::from_snapshots(&live_revision_samples);
    let live_total = live_revision.total.expect("live-edit samples have totals");
    eprintln!(
        "live-edit.sparse-24-voice: p50 {:?}, p95 {:?}, phases {:?}",
        live_total.p50, live_total.p95, live_revision.phases
    );
    assert!(
        live_total.p95 <= Duration::from_millis(50),
        "sparse live edit p95 {:?} exceeded explicit budget {:?}",
        live_total.p95,
        Duration::from_millis(50)
    );

    let mut incremental =
        IncrementalForeignDocument::new(Language::Tidal, TIDAL_A).expect("Tidal fixture parses");
    let mut edit = 0_usize;
    let incremental_edit = measure(|| {
        let source = if edit.is_multiple_of(2) {
            TIDAL_B
        } else {
            TIDAL_A
        };
        black_box(
            incremental
                .update(source)
                .expect("incremental edit applies"),
        );
        edit += 1;
    });
    assert_budget(
        "incremental-edit.tidal-local-token",
        incremental_edit,
        Duration::from_millis(2),
    );
    assert_eq!(incremental.stats().full_projection_rebuilds, 0);

    let transport = Transport::new();
    transport.set_sample_rate(SAMPLE_RATE);
    transport.play();
    let engine = Engine::new(transport.clone());
    let mut dispatch = Vec::<DispatchedEvent>::with_capacity(engine.dispatch_buffer_capacity());
    let mut synth = DefaultSynth::new(SAMPLE_RATE as f32);
    let mut output = vec![0.0_f32; BLOCK_FRAMES as usize * 2];
    for key in 48..60 {
        synth.note_on(0, key, 70, 0);
    }
    synth.render_block(&mut output, BLOCK_FRAMES);
    engine.schedule(
        0,
        SchedEvent::NoteOn {
            channel: 0,
            key: 72,
            velocity: 80,
            destination: Destination::EMPTY,
        },
    );
    let callback = measure(|| {
        let (start, end) = transport.advance(BLOCK_FRAMES);
        engine.pump_block_window_into(start, end, BLOCK_FRAMES, &mut dispatch);
        synth.render_block(&mut output, BLOCK_FRAMES);
        black_box(&output);
    });
    let callback_deadline =
        Duration::from_secs_f64(f64::from(BLOCK_FRAMES) / f64::from(SAMPLE_RATE));
    assert_budget("audio-callback.synth-12-voice", callback, callback_deadline);

    let render_session = audio_session();
    let render_options = RuntimeOptions {
        auto_start_arrangement: true,
        enable_builtin_synth: false,
        ..RuntimeOptions::default()
    };
    let rendered_frames = SAMPLE_RATE / 4;
    let render = measure(|| {
        black_box(
            render_offline(
                render_session.clone(),
                LivePlugins::empty(),
                &render_options,
                SAMPLE_RATE,
                BLOCK_FRAMES,
                u64::from(rendered_frames),
            )
            .expect("offline render completes"),
        );
    });
    let realtime = Duration::from_secs_f64(f64::from(rendered_frames) / f64::from(SAMPLE_RATE));
    let render_budget = realtime / 2;
    assert_budget("render.audio-loop-quarter-second", render, render_budget);
    eprintln!(
        "render throughput: {:.2}x realtime at p95",
        realtime.as_secs_f64() / render.p95.as_secs_f64()
    );
}
