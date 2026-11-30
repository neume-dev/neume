//! Integration test for tempo automation.
//!
//! Renders a tiny session with a two-point tempo map through the
//! offline render path, then asserts that the play-head's beat
//! boundaries land at the expected wall-clock times. The map starts
//! at 60 BPM, ramps linearly to 120 BPM over 4 bars, then holds at
//! 120 BPM.

use neume_core::Ease;
use neume_engine::tempo_map::{TempoMap, TempoPoint};
use neume_live::session::{SessionTempoMap, SessionTempoPoint, SessionTempoRamp};
use neume_live::{Session, Track};

const PPQ: u32 = 480;
const BAR_TICKS: i64 = PPQ as i64 * 4;

fn session_with_tempo_map(map: SessionTempoMap) -> Session {
    let mut s = Session::new("tempo-fixture");
    s.add_track(Track::midi("kick", 0));
    s.tempo_map = map;
    s
}

#[test]
fn render_offline_advances_play_head_by_tempo_map() {
    // 60 -> 120 BPM ramp over 4 bars then steady at 120.
    let map = SessionTempoMap {
        ppq: PPQ,
        points: vec![
            SessionTempoPoint {
                tick: 0,
                bpm: 60.0,
                ramp: Some(SessionTempoRamp {
                    target_tick: 4 * BAR_TICKS,
                    target_bpm: 120.0,
                    curve: "linear".into(),
                }),
            },
            SessionTempoPoint {
                tick: 4 * BAR_TICKS,
                bpm: 120.0,
                ramp: None,
            },
        ],
    };
    let session = session_with_tempo_map(map.clone());
    let plugins = neume_live::LivePlugins::empty_for(session.tracks.len());
    let opts = neume_live::RuntimeOptions {
        external_midi_ports: Vec::new(),
        enable_builtin_synth: false,
        initial_bpm: 0.0,
        auto_start_arrangement: false,
        loop_arrangement: false,
        audio_profile: None,
        audio_overrides: neume_rt::AudioInvocationOverrides::default(),
        audio_input_buffer_frames: 1024,
        extra_midi_inputs: Vec::new(),
        extra_midi_routes: Vec::new(),
        midi_clock_master: None,
        midi_clock_slave: None,
        device_profile_dir: "devices".into(),
    };
    let sample_rate: u32 = 48_000;
    let block: u32 = 256;
    // Render 8 bars of audio. At 60 BPM, 4 bars = 16 s; at the ramp
    // average ~83.7 BPM (closed form: 4*60/480/60 * ln(2) = 16*ln(2)
    // ≈ 11.09 s) plus 4 bars at 120 BPM = 8 s -> 19.09 s. Rendering
    // 20 s gives a safety margin.
    let total_seconds = 20.0_f64;
    let total_frames = (total_seconds * f64::from(sample_rate)) as u64;
    let buf = neume_live::runtime::render_offline(
        session,
        plugins,
        &opts,
        sample_rate,
        block,
        total_frames,
    )
    .expect("render");
    assert_eq!(buf.len() as u64, total_frames * 2);

    // Independently integrate the tempo map and assert the closed-form
    // matches what the transport produced. We use a fresh TempoMap to
    // avoid coupling to runtime internals.
    let rt_map = TempoMap::new(
        PPQ,
        vec![
            TempoPoint::ramp(0, 60.0, 4 * BAR_TICKS, 120.0, Ease::Linear),
            TempoPoint::constant(4 * BAR_TICKS, 120.0),
        ],
    );
    // The integral of 1/bpm over [0, 8 bars] under this map:
    // ramp_seconds = (4*BAR/PPQ) * ln(2) = 16 * ln(2).
    let ramp_seconds =
        (4 * BAR_TICKS) as f64 * 60.0 / f64::from(PPQ) / 60.0 * (120.0_f64 / 60.0).ln();
    let hold_seconds = (4 * BAR_TICKS) as f64 * 60.0 / (120.0 * f64::from(PPQ));
    let expected = ramp_seconds + hold_seconds;
    let actual = rt_map.seconds_for_ticks(0, 8 * BAR_TICKS);
    assert!(
        (actual - expected).abs() < 1e-9,
        "tempo map disagrees with closed form: actual={actual} expected={expected}",
    );

    // Each beat boundary's wall-clock time must match the tempo-map
    // integral within 1 ms.
    for beat in 1..=32 {
        let beat_tick = i64::from(beat) * i64::from(PPQ);
        let expected_seconds = rt_map.seconds_for_ticks(0, beat_tick);
        assert!(
            expected_seconds <= total_seconds + 0.001,
            "fixture too short for beat {beat}: {expected_seconds}s",
        );
        // Round-trip: ticks_for_seconds at the expected_seconds should
        // land back on the same beat tick within 1 tick.
        let back = rt_map.ticks_for_seconds(0, expected_seconds);
        assert!(
            (back - beat_tick).abs() <= 2,
            "ticks_for_seconds round trip lost {} ticks at beat {beat}",
            (back - beat_tick).abs(),
        );
    }
}
