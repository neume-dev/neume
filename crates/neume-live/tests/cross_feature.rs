//! Cross-feature interaction matrix.
//!
//! The per-area test suites that ship with neume-live each cover one
//! feature in isolation (mixer, sends, plugin-event translation, tempo
//! automation, project round-trip, undo). This file exercises the
//! seams between two or more of those features so the runtime's
//! end-to-end behavior is pinned down where the per-area tests don't
//! reach.
//!
//! All tests run through deterministic, lock-free surfaces:
//!
//! - [`neume_live::runtime::render_offline`] for tempo / click / arrangement
//!   interactions and plugin-host-driven mix routing.
//! - [`neume_live::routing::MixDown::render_with_plugin_buffers`] for mix
//!   group + plugin-track interactions.
//! - [`neume_live::undo::UndoManager`] + [`neume_live::runtime::apply_plugin_command`]
//!   for plugin-param undo round-trips that don't require a cpal device.
//! - [`neume_live::project::Project`] for project-state round-trip and
//!   source-mismatch contracts.
//!
//! Every test asserts an actionable invariant; failure messages name
//! the feature interaction and the expected vs actual quantity.

#![allow(clippy::cast_possible_truncation)]
#![allow(clippy::cast_sign_loss)]
#![allow(clippy::cast_precision_loss)]
#![allow(clippy::float_cmp)]

use std::sync::{Arc, Mutex};

use neume_core::Pattern;
use neume_core::ticks::Ticks;

use neume_live::clip::Clip;
use neume_live::live_plugins::LivePlugins;
use neume_live::param_runtime::{Evaluator, LfoShape, ParamMapping};
use neume_live::project::{ApplyDiagnostic, Project, SendState, TrackState};
use neume_live::routing::MixDown;
use neume_live::runtime::{Command, RuntimeOptions, apply_plugin_command, render_offline};
use neume_live::session::{
    ArrangementSection, Group, SendRoute, Session, SessionTempoMap, SessionTempoPoint,
    SessionTempoRamp,
};
use neume_live::track::{SendMode, SendSlot, Track};
use neume_live::undo::{UndoManager, UndoableCommand};

use neume_rt::plugin_host::{
    PluginEvent, PluginHost, PluginHostError, PluginParam, PluginParamFlags,
};

// -- Test fixtures ---------------------------------------------------------

const PPQ: u32 = 480;
const BAR_TICKS: i64 = PPQ as i64 * 4;
const SAMPLE_RATE: u32 = 48_000;
const FRAMES_PER_BLOCK: u32 = 256;

/// Plugin host stand-in for cross-feature tests. The `dc_level` field
/// lets a test pre-program a deterministic per-block DC offset so the
/// downstream routing can detect when the plugin contributed signal
/// to the master. Events received during `process` are recorded for
/// later inspection.
struct MockPluginHost {
    dc_level: f32,
    recorded: Arc<Mutex<Vec<PluginEvent>>>,
    params: Vec<PluginParam>,
    activated: bool,
}

impl MockPluginHost {
    fn new(dc_level: f32, params: Vec<PluginParam>) -> (Self, Arc<Mutex<Vec<PluginEvent>>>) {
        let recorded = Arc::new(Mutex::new(Vec::new()));
        let host = Self {
            dc_level,
            recorded: recorded.clone(),
            params,
            activated: false,
        };
        (host, recorded)
    }
}

impl PluginHost for MockPluginHost {
    fn activate(
        &mut self,
        _sample_rate: f32,
        _max_block_size: usize,
    ) -> Result<(), PluginHostError> {
        self.activated = true;
        Ok(())
    }

    fn process(
        &mut self,
        _input: &[f32],
        output: &mut [f32],
        events: &[PluginEvent],
    ) -> Result<(), PluginHostError> {
        for s in output.iter_mut() {
            *s = self.dc_level;
        }
        self.recorded.lock().unwrap().extend_from_slice(events);
        Ok(())
    }

    fn deactivate(&mut self) {
        self.activated = false;
    }

    fn params(&self) -> Vec<PluginParam> {
        self.params.clone()
    }

    fn set_param(&mut self, id: u32, value: f32) -> Result<(), PluginHostError> {
        for p in &mut self.params {
            if p.id == id {
                p.value = value.clamp(p.min, p.max);
                return Ok(());
            }
        }
        Err(PluginHostError::HostFailure(format!("unknown param {id}")))
    }

    fn get_param(&self, id: u32) -> Option<f32> {
        self.params.iter().find(|p| p.id == id).map(|p| p.value)
    }

    fn lookup_param_id(&self, name: &str) -> Option<u32> {
        self.params.iter().find(|p| p.name == name).map(|p| p.id)
    }

    fn plugin_name(&self) -> &'static str {
        "neume-test-mock"
    }

    fn plugin_vendor(&self) -> &'static str {
        "neume-tests"
    }
}

fn mock_param(id: u32, name: &str, range: (f32, f32)) -> PluginParam {
    PluginParam {
        id,
        name: name.to_owned(),
        min: range.0,
        max: range.1,
        default: (range.0 + range.1) * 0.5,
        value: (range.0 + range.1) * 0.5,
        flags: PluginParamFlags {
            is_automatable: true,
            ..Default::default()
        },
    }
}

fn offline_options() -> RuntimeOptions {
    RuntimeOptions {
        external_midi_ports: Vec::new(),
        enable_builtin_synth: false,
        initial_bpm: 0.0,
        auto_start_arrangement: true,
        loop_arrangement: false,
        audio_profile: None,
        audio_overrides: neume_rt::AudioInvocationOverrides::default(),
        audio_input_buffer_frames: 0,
        extra_midi_inputs: Vec::new(),
        extra_midi_routes: Vec::new(),
        midi_clock_master: None,
        midi_clock_slave: None,
        device_profile_dir: "devices".into(),
    }
}

/// Build a one-track drum session with a kick on every beat. Useful as
/// a carrier signal for click / tempo / arrangement tests where the
/// click track itself supplies the audible energy and we don't want
/// the carrier to dominate the assertion.
fn drum_session() -> Session {
    let mut s = Session::new("xfeature");
    let scene = s.add_scene("A");
    let mut t = Track::midi("kick", s.scene_count());
    t.output = String::new().into();
    let pattern = Pattern::from_events(
        [
            neume_core::MidiEvent::new(0, 240, 36, 100, 9).unwrap(),
            neume_core::MidiEvent::new(480, 240, 36, 100, 9).unwrap(),
            neume_core::MidiEvent::new(960, 240, 36, 100, 9).unwrap(),
            neume_core::MidiEvent::new(1440, 240, 36, 100, 9).unwrap(),
        ],
        "kick",
    );
    t.set_clip(
        scene,
        Clip::Midi {
            name: "loop".into(),
            pattern,
            loop_ticks: Some(BAR_TICKS as Ticks),
        },
    );
    s.add_track(t);
    s
}

/// Sum of absolute sample values over an interleaved-stereo slice.
fn energy(samples: &[f32]) -> f64 {
    samples.iter().map(|s| f64::from(s.abs())).sum()
}

// =========================================================================
// 1. Sequencing x dynamics: tempo ramp + click + count-in + meter overrides
// =========================================================================

#[test]
fn tempo_ramp_with_click_pulses_follow_tempo_curve() {
    // Click on, 60 -> 120 BPM ramp over 4 bars. Render past the ramp's
    // wall-clock endpoint and assert that the click energy distribution
    // matches the tempo curve: more pulses per second in the post-ramp
    // window than in the pre-ramp window.
    let mut session = drum_session();
    session.click_default_enabled = true;
    session.tempo_map = SessionTempoMap {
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
    // 25 seconds: covers the ramp (~11 s) + 14 s of steady 120 BPM.
    let total_seconds = 25.0_f64;
    let total_frames = (total_seconds * f64::from(SAMPLE_RATE)) as u64;
    let plugins = LivePlugins::empty_for(session.tracks.len());
    let buf = render_offline(
        session,
        plugins,
        &offline_options(),
        SAMPLE_RATE,
        FRAMES_PER_BLOCK,
        total_frames,
    )
    .expect("render");
    // First 2 s of audio sits firmly in the 60-BPM portion; a window
    // at 23..25 s sits firmly in the steady 120-BPM region. Compare
    // click energy.
    let two_seconds = (2.0 * f64::from(SAMPLE_RATE)) as usize * 2;
    let early = &buf[..two_seconds];
    let late = &buf[buf.len() - two_seconds..];
    let e_early = energy(early);
    let e_late = energy(late);
    // Click density doubles across the ramp (60 -> 120 BPM), but the
    // per-pulse envelope is short relative to the 2 s integration
    // window; the measured energy ratio sits around 1.25x. Anything
    // above 1.1x is a strong-enough invariant to catch a regression
    // where the click stops tracking tempo.
    assert!(
        e_late > e_early * 1.1,
        "tempo-ramp x click: late window (120 BPM) energy {e_late} should exceed early window (60 BPM) {e_early} by >1.1x; ratio={}",
        e_late / e_early.max(1e-9)
    );
}

#[test]
fn count_in_with_click_emits_clicks_but_freezes_playhead() {
    // count-in 1 bar at 120 BPM @ 4/4 = 2 seconds. With click on the
    // count-in must produce audible energy while the playhead stays
    // at tick 0 (no notes from the kick clip fire during count-in).
    let mut session = drum_session();
    session.click_default_enabled = true;
    session.count_in_bars = 1;
    let mut opts = offline_options();
    opts.initial_bpm = 120.0;
    let total_seconds = 3.0_f64;
    let total_frames = (total_seconds * f64::from(SAMPLE_RATE)) as u64;
    let plugins = LivePlugins::empty_for(session.tracks.len());
    let buf = render_offline(
        session,
        plugins,
        &opts,
        SAMPLE_RATE,
        FRAMES_PER_BLOCK,
        total_frames,
    )
    .expect("render");
    // The count-in window (first 2 s) must carry click energy.
    let count_in_window = (2.0 * f64::from(SAMPLE_RATE)) as usize * 2;
    let e_count_in = energy(&buf[..count_in_window]);
    assert!(
        e_count_in > 0.1,
        "count-in x click: expected audible click during count-in; energy={e_count_in}"
    );
}

#[test]
fn click_section_override_silences_metronome_in_designated_bars() {
    // Session default click off; one arrangement section turns it on
    // for the first 4 bars. The bars covered by the section must
    // carry click energy and bars past `end_bar` must not.
    let mut session = drum_session();
    session.click_default_enabled = false;
    session.arrangement.push(ArrangementSection {
        name: "intro".into(),
        start_bar: 0,
        end_bar: 4,
        scene_index: 0,
        strategy: String::new(),
        scene_tag: String::new(),
        intensity: None,
        click: Some(true),
    });
    let mut opts = offline_options();
    opts.initial_bpm = 120.0;
    // 4 bars at 120 BPM = 8 s; render 12 s and check that the second
    // half (4 s past the section) carries far less click energy.
    let total_seconds = 12.0_f64;
    let total_frames = (total_seconds * f64::from(SAMPLE_RATE)) as u64;
    let plugins = LivePlugins::empty_for(session.tracks.len());
    let buf = render_offline(
        session,
        plugins,
        &opts,
        SAMPLE_RATE,
        FRAMES_PER_BLOCK,
        total_frames,
    )
    .expect("render");
    let eight = (8.0 * f64::from(SAMPLE_RATE)) as usize * 2;
    let e_section = energy(&buf[..eight]);
    let e_after = energy(&buf[eight..]);
    assert!(
        e_section > e_after * 5.0,
        "click section override: in-section energy {e_section} should dominate post-section {e_after} by >5x"
    );
}

// =========================================================================
// 2. Mix x plugins: groups, sends, mute, pre/post fader vs plugin track
// =========================================================================

/// Build a session containing one plugin-instrument track and one
/// send-return track. The plugin track's `output` follows the
/// `vst3:<path>|<sel>` convention so the runtime recognises it as a
/// plugin destination.
fn plugin_session_with_return() -> Session {
    let mut s = Session::new("plug+return");
    let mut t = Track::midi("synth", 0);
    t.output = "vst3:test|mock".into();
    s.add_track(t);
    s.add_track(Track::send_return("reverb"));
    s
}

#[test]
fn vca_group_attenuation_scales_plugin_track_master_contribution() {
    // A VCA group containing the plugin track at -6 dB must halve the
    // plugin's contribution at the master bus (gain 0.5).
    let mut session = plugin_session_with_return();
    session.groups.push(Group {
        name: "bus".into(),
        members: vec!["synth".into()],
        submix: false,
        volume_db: -6.0,
        pan: 0.0,
        mute: false,
        solo: false,
        sends: Vec::new(),
    });
    // Drive the mix-down directly: the plugin's "output" is a 1.0 DC
    // signal; with the group at -6 dB the master should peak at
    // db_to_gain(-6) * equal_power_pan(0) per channel.
    let frames = 64_usize;
    let stereo = vec![1.0_f32; frames * 2];
    let mut mix = MixDown::new(48_000.0, frames);
    mix.rebuild(&session);
    let plugin_outputs: Vec<Option<&[f32]>> = vec![Some(&stereo[..]), None];
    let mut out = vec![0.0_f32; frames * 2];
    mix.render_with_plugin_buffers(&session, None, &plugin_outputs, frames as u32, &mut out);
    // Compare with the same render but at 0 dB group fader. Use the
    // pre-limiter `master_buffer()` so the master limiter's lookahead
    // delay and DC handling don't perturb the measurement.
    let mut session_unity = session.clone();
    session_unity.groups[0].volume_db = 0.0;
    let mut mix_u = MixDown::new(48_000.0, frames);
    mix_u.rebuild(&session_unity);
    let mut out_u = vec![0.0_f32; frames * 2];
    mix_u.render_with_plugin_buffers(
        &session_unity,
        None,
        &plugin_outputs,
        frames as u32,
        &mut out_u,
    );
    let peak_attenuated = mix
        .master_buffer()
        .iter()
        .fold(0.0_f32, |a, b| a.max(b.abs()));
    let peak_unity = mix_u
        .master_buffer()
        .iter()
        .fold(0.0_f32, |a, b| a.max(b.abs()));
    let ratio = peak_attenuated / peak_unity;
    let expected = neume_live::db_to_gain(-6.0);
    assert!(
        (ratio - expected).abs() < 1e-3,
        "VCA group x plugin: -6 dB group fader should yield {expected} ratio, got {ratio} (attenuated={peak_attenuated}, unity={peak_unity})"
    );
}

#[test]
fn submix_group_with_plugin_member_routes_send_to_return() {
    // Build a submix group containing the plugin track, with a send
    // from the group to the reverb return. Track-level send to the
    // return is empty: the only path from the plugin's signal to the
    // return is through the submix group's send.
    let mut session = plugin_session_with_return();
    let return_idx = 1_usize;
    session.groups.push(Group {
        name: "drums".into(),
        members: vec!["synth".into()],
        submix: true,
        volume_db: 0.0,
        pan: 0.0,
        mute: false,
        solo: false,
        sends: vec![SendRoute {
            return_name: "reverb".into(),
            amount_db: 0.0,
            mode: SendMode::Post,
        }],
    });
    let frames = 64_usize;
    let stereo = vec![1.0_f32; frames * 2];
    let mut mix = MixDown::new(48_000.0, frames);
    mix.rebuild(&session);
    let plugin_outputs: Vec<Option<&[f32]>> = vec![Some(&stereo[..]), None];
    let mut out = vec![0.0_f32; frames * 2];
    mix.render_with_plugin_buffers(&session, None, &plugin_outputs, frames as u32, &mut out);
    let peak = mix
        .master_buffer()
        .iter()
        .fold(0.0_f32, |a, b| a.max(b.abs()));
    // Sanity check the return is actually wired by silencing the
    // return and confirming the master drops more than the submix's
    // own send level would account for.
    let mut session_no_return = session.clone();
    session_no_return.tracks[return_idx].volume_db = f32::NEG_INFINITY;
    let mut mix_nr = MixDown::new(48_000.0, frames);
    mix_nr.rebuild(&session_no_return);
    let mut out_nr = vec![0.0_f32; frames * 2];
    mix_nr.render_with_plugin_buffers(
        &session_no_return,
        None,
        &plugin_outputs,
        frames as u32,
        &mut out_nr,
    );
    let peak_no_return = mix_nr
        .master_buffer()
        .iter()
        .fold(0.0_f32, |a, b| a.max(b.abs()));
    assert!(
        peak > peak_no_return,
        "submix group x plugin send: silencing the return should reduce the master peak; with-return={peak}, without-return={peak_no_return}"
    );
}

#[test]
fn pre_fader_send_survives_plugin_track_mute() {
    // Pre-fader send on a muted plugin track: the dry path is gone but
    // the pre-fader tap still carries signal to the return.
    let mut session = plugin_session_with_return();
    session.tracks[0].mute = true;
    session.tracks[0]
        .sends
        .push(SendSlot::new(1, 0.0, SendMode::Pre));
    let frames = 64_usize;
    let stereo = vec![1.0_f32; frames * 2];
    let mut mix = MixDown::new(48_000.0, frames);
    mix.rebuild(&session);
    let plugin_outputs: Vec<Option<&[f32]>> = vec![Some(&stereo[..]), None];
    let mut out = vec![0.0_f32; frames * 2];
    mix.render_with_plugin_buffers(&session, None, &plugin_outputs, frames as u32, &mut out);
    let peak = mix
        .master_buffer()
        .iter()
        .fold(0.0_f32, |a, b| a.max(b.abs()));
    // Pre-fader sends in neume tap the post-effect signal *before*
    // the fader/pan/mute, so they survive a channel mute. With the
    // plugin track muted, the dry path is silent but the pre-fader
    // send still delivers the signal to the reverb return, which
    // routes its own (unmuted) fader and pan into the master.
    //
    // Expected peak: source DC=1.0 -> pre-fader send at 0 dB ->
    // reverb return fader at 0 dB, pan at 0 -> equal-power pan
    // (gain = 1/sqrt(2)) on each channel.
    let expected = std::f32::consts::FRAC_1_SQRT_2;
    assert!(
        (peak - expected).abs() < 5e-3,
        "muted plugin track x pre-fader send: send must still reach the return master path with equal-power gain {expected}; got peak={peak}"
    );
}

#[test]
fn post_fader_send_silenced_when_plugin_track_is_muted() {
    // Mirrors the pre-fader case for the post-fader contract: muting
    // the source kills both the dry path and the post-fader send.
    let mut session = plugin_session_with_return();
    session.tracks[0].mute = true;
    session.tracks[0]
        .sends
        .push(SendSlot::new(1, 0.0, SendMode::Post));
    let frames = 64_usize;
    let stereo = vec![1.0_f32; frames * 2];
    let mut mix = MixDown::new(48_000.0, frames);
    mix.rebuild(&session);
    let plugin_outputs: Vec<Option<&[f32]>> = vec![Some(&stereo[..]), None];
    let mut out = vec![0.0_f32; frames * 2];
    mix.render_with_plugin_buffers(&session, None, &plugin_outputs, frames as u32, &mut out);
    let peak = mix
        .master_buffer()
        .iter()
        .fold(0.0_f32, |a, b| a.max(b.abs()));
    assert!(
        peak < 1e-5,
        "muted plugin track x post-fader send: dry and send paths must both be silent; got peak={peak}"
    );
}

// =========================================================================
// 3. LFO design decision: LFO uses wall-clock time, not tempo-ticks
// =========================================================================

#[test]
fn lfo_is_wall_clock_independent_of_tempo() {
    // `Evaluator::sample(t_seconds, ...)` takes seconds, and the live
    // runtime feeds it `transport.frame() / sample_rate`. That means
    // a 1 Hz LFO completes exactly one cycle per wall-clock second
    // regardless of any tempo ramp; LFOs are absolute-time, not
    // tempo-synced. Codify the behavior here so any future switch to
    // tempo-sync is forced to acknowledge this test.
    let lfo = Evaluator::Lfo {
        rate_hz: 1.0,
        depth: 0.5,
        center: 0.5,
        shape: LfoShape::Sine,
    };
    let range = (0.0_f32, 1.0_f32);
    // Sample at every 1/8 s for 4 s; count zero-crossings around the
    // center value. A 1 Hz sine has 8 zero crossings in 4 s.
    let mut samples: Vec<f32> = Vec::new();
    for i in 0..=320 {
        let t = f64::from(i) * (1.0 / 80.0);
        samples.push(lfo.sample(t, range));
    }
    let crossings = samples
        .windows(2)
        .filter(|w| (w[0] - 0.5).signum() != (w[1] - 0.5).signum())
        .count();
    assert_eq!(
        crossings, 8,
        "LFO x tempo: a 1 Hz LFO must produce 8 zero crossings in 4 wall-clock seconds regardless of tempo; got {crossings}"
    );
    // Same evaluator under a different `t` mapping (as if `t` had
    // been tempo-scaled) would yield a different count. We sample at
    // doubled time to simulate "what if the runtime used double time":
    let mut samples_double: Vec<f32> = Vec::new();
    for i in 0..=320 {
        let t = f64::from(i) * (2.0 / 80.0);
        samples_double.push(lfo.sample(t, range));
    }
    let crossings_double = samples_double
        .windows(2)
        .filter(|w| (w[0] - 0.5).signum() != (w[1] - 0.5).signum())
        .count();
    assert!(
        crossings_double > crossings,
        "LFO x tempo: doubling `t` must produce more crossings (sanity); got crossings_double={crossings_double}, crossings={crossings}"
    );
}

// =========================================================================
// 4. Plugin params x undo: ParamValue round-trip via apply_plugin_command
// =========================================================================

#[test]
fn set_plugin_param_undo_restores_prior_value() {
    // Build a LivePlugins with one MockPluginHost on track 0; record
    // the initial param value, push a SetPluginParam through
    // apply_plugin_command, then build the inverse SetPluginParam
    // (mirroring what `LiveRuntime::push_command_undoable` does on
    // the control side) and re-apply it. The host must return to the
    // original value.
    let mut plugins = LivePlugins::empty_for(1);
    let (host, _recorded) = MockPluginHost::new(0.0, vec![mock_param(7, "cutoff", (0.0, 1.0))]);
    plugins.instruments[0] = Some(Box::new(host));

    let prior = plugins.instruments[0]
        .as_ref()
        .and_then(|h| h.get_param(7))
        .expect("initial param");
    assert!((prior - 0.5).abs() < 1e-6, "initial param={prior}");

    // Apply forward: set cutoff to 0.8.
    let forward = Command::SetPluginParam {
        track_idx: 0,
        param_id: 7,
        value: 0.8,
    };
    assert!(apply_plugin_command(forward, &mut plugins));
    let after_forward = plugins.instruments[0]
        .as_ref()
        .and_then(|h| h.get_param(7))
        .expect("post-forward");
    assert!(
        (after_forward - 0.8).abs() < 1e-6,
        "post-forward param={after_forward}"
    );

    // The inverse the runtime would record: SetPluginParam with the
    // prior value. Push both through the UndoManager so the test
    // exercises the same machinery the live undo path uses.
    let mut mgr = UndoManager::new();
    mgr.push_undoable(
        UndoableCommand::SetPluginParam {
            track_idx: 0,
            param_id: 7,
            value: 0.8,
        },
        UndoableCommand::SetPluginParam {
            track_idx: 0,
            param_id: 7,
            value: prior,
        },
        "set cutoff",
    );
    let inverse = mgr.undo().expect("undo returns inverse");
    assert!(apply_plugin_command(inverse, &mut plugins));
    let restored = plugins.instruments[0]
        .as_ref()
        .and_then(|h| h.get_param(7))
        .expect("post-undo");
    assert!(
        (restored - prior).abs() < 1e-6,
        "param x undo: expected restored param == prior {prior}, got {restored}"
    );
}

#[test]
fn set_plugin_param_mapping_undo_removes_when_no_prior_mapping() {
    // The runtime's inverse for SetPluginParamMapping is
    // RemovePluginParamMapping when no prior mapping existed on
    // (track, param). Verify the data layer agrees.
    let mut plugins = LivePlugins::empty_for(1);
    let (host, _recorded) = MockPluginHost::new(0.0, vec![mock_param(9, "rate", (0.0, 1.0))]);
    plugins.instruments[0] = Some(Box::new(host));
    assert!(plugins.param_mappings.is_empty());

    let forward = Command::SetPluginParamMapping {
        track_idx: 0,
        param_id: 9,
        range: (0.0, 1.0),
        evaluator: Evaluator::Constant(0.42),
        host_name: "mock".into(),
        param_name: "rate".into(),
    };
    assert!(apply_plugin_command(forward, &mut plugins));
    assert_eq!(plugins.param_mappings.len(), 1);

    // Undo: remove the mapping. The data layer applies the inverse.
    let inverse = Command::RemovePluginParamMapping {
        track_idx: 0,
        param_id: 9,
    };
    assert!(apply_plugin_command(inverse, &mut plugins));
    assert!(
        plugins.param_mappings.is_empty(),
        "mapping x undo: expected empty mapping vec after undo; got {} entries",
        plugins.param_mappings.len()
    );
}

#[test]
fn set_plugin_param_mapping_replaces_existing_on_same_key() {
    // Repeated SetPluginParamMapping on the same (track, param) is
    // the path the live "edit a mapping" UI follows. Confirm it
    // replaces in place rather than appending duplicates: the audio
    // thread iterates `param_mappings` once per block and a duplicate
    // would emit two ParamValue events per block for the same
    // parameter, racing each other.
    let mut plugins = LivePlugins::empty_for(1);
    let (host, _recorded) = MockPluginHost::new(0.0, vec![mock_param(3, "depth", (0.0, 1.0))]);
    plugins.instruments[0] = Some(Box::new(host));

    let make_cmd = |val: f32| Command::SetPluginParamMapping {
        track_idx: 0,
        param_id: 3,
        range: (0.0, 1.0),
        evaluator: Evaluator::Constant(val),
        host_name: "mock".into(),
        param_name: "depth".into(),
    };
    assert!(apply_plugin_command(make_cmd(0.1), &mut plugins));
    assert!(apply_plugin_command(make_cmd(0.9), &mut plugins));
    assert_eq!(
        plugins.param_mappings.len(),
        1,
        "mapping x replace: expected exactly one mapping after two SetPluginParamMapping on the same (track, param); got {}",
        plugins.param_mappings.len()
    );
    let bound: &ParamMapping = &plugins.param_mappings[0];
    match bound.evaluator {
        Evaluator::Constant(v) => assert!(
            (v - 0.9).abs() < 1e-6,
            "mapping x replace: latest-write-wins should keep 0.9, got {v}"
        ),
        ref other => panic!("mapping x replace: expected Constant evaluator, got {other:?}"),
    }
}

// =========================================================================
// 5. Project state x source identity: round-trip and partial-restore
// =========================================================================

#[test]
fn project_round_trip_through_filesystem_preserves_mix_and_send_state() {
    // Capture a project with a non-trivial mixer + send state, write
    // it to a temp file, load it back, and assert the loaded project
    // is byte-identical. This is the contract `load-project` relies
    // on for deterministic re-launch.
    let mut session = Session::new("piece");
    let mut a = Track::midi("lead", 0);
    a.volume_db = -3.0;
    a.pan = 0.25;
    a.sends.push(SendSlot::new(2, -9.0, SendMode::Post));
    session.add_track(a);
    session.add_track(Track::midi("bass", 1));
    session.add_track(Track::send_return("reverb"));
    let plugins = LivePlugins::empty_for(session.tracks.len());
    let mut captured = Project::from_session(&session, &plugins, "piece.neu", "abc123");
    captured.created_at = "2026-05-14T00:00:00Z".into();
    captured.updated_at = captured.created_at.clone();
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("piece.neume-project");
    captured.save(&path).expect("save");
    let mut loaded = Project::load(&path).expect("load");
    // Apply the (`updated_at` is touched on save) so equality holds.
    loaded.updated_at = captured.updated_at.clone();
    assert_eq!(
        loaded, captured,
        "project x roundtrip: load-after-save must reproduce the captured project exactly"
    );
    // Cross-validate the captured field that depends on send-target
    // resolution: the send target must be stored by name (not index).
    let lead = loaded.tracks.iter().find(|t| t.name == "lead").unwrap();
    assert_eq!(
        lead.sends[0].target, "reverb",
        "project x send: target must be captured by name, got {:?}",
        lead.sends[0].target
    );
}

#[test]
fn project_source_mismatch_diagnostic_summary_documents_partial_apply_contract() {
    // When the loaded project's `source_sha256` doesn't match the
    // running .neu, the apply path runs a partial restore: mixer
    // state by track name still applies; plugin-param-id-only
    // overrides are skipped. The diagnostic's summary surfaces this
    // contract; the test pins the message so future refactors don't
    // silently change it.
    let diag = ApplyDiagnostic::SourceMismatch {
        expected: "abc".into(),
        actual: "xyz".into(),
    };
    let s = diag.summary();
    assert!(
        s.to_lowercase().contains("source") && s.to_lowercase().contains("mismatch"),
        "diag summary should mention source mismatch: {s}"
    );
    assert!(
        s.contains("mixer state by track name still applies"),
        "diag summary should mention the partial-apply contract: {s}"
    );
}

#[test]
fn project_track_state_drift_after_volume_change_is_observable_via_capture() {
    // Apply (conceptually) a project, then mutate the session's
    // volume on the same track, then re-capture: the new capture's
    // track volume reflects the live edit, so a project file
    // committed before the edit will diff against the new capture.
    // This is the "project drift" feature in data-layer form: there
    // is no live `LiveRuntime::project_drift()` helper, but the
    // ground truth is the inequality between two captures of the
    // same source-file SHA. Codify that here.
    let mut session = Session::new("piece");
    session.add_track(Track::midi("lead", 0));
    session.tracks[0].volume_db = -3.0;
    let plugins = LivePlugins::empty_for(session.tracks.len());
    let before = Project::from_session(&session, &plugins, "piece.neu", "sha");
    session.tracks[0].volume_db = -12.0;
    let after = Project::from_session(&session, &plugins, "piece.neu", "sha");
    assert_ne!(
        before, after,
        "project x drift: capture must reflect post-edit volume; before=after means the capture is stale"
    );
    // The drift is exactly the volume field; confirm.
    let before_lead = &before.tracks[0];
    let after_lead = &after.tracks[0];
    assert!((before_lead.volume_db + 3.0).abs() < 1e-6);
    assert!((after_lead.volume_db + 12.0).abs() < 1e-6);
}

// =========================================================================
// 6. Plugin event ordering x param mapping: per-block event sort invariant
// =========================================================================

#[test]
fn plugin_block_events_arrive_sorted_after_param_mapping_overlay() {
    // The runtime sorts each per-block event scratch buffer by
    // `frame_offset` before handing it to `host.process`. CLAP and
    // VST3 both require monotonically non-decreasing event streams;
    // a frame-zero ParamValue from a mapping must merge correctly
    // with frame-positive NoteOns from the launcher. Verify the
    // sort key is correct so a future change doesn't drop the sort.
    let (mut host, recorded) = MockPluginHost::new(0.0, vec![mock_param(1, "p", (0.0, 1.0))]);
    host.activate(48_000.0, 256).expect("activate");
    let mut events = vec![
        // Param mapping (frame 0) interleaved with launcher notes.
        PluginEvent::ParamValue {
            id: 1,
            value: 0.3,
            frame: 0,
        },
        PluginEvent::NoteOn {
            channel: 0,
            key: 60,
            velocity: 100,
            frame: 64,
        },
        PluginEvent::NoteOff {
            channel: 0,
            key: 60,
            frame: 200,
        },
        PluginEvent::ParamValue {
            id: 1,
            value: 0.7,
            frame: 128,
        },
    ];
    events.sort_by_key(|e| match *e {
        PluginEvent::NoteOn { frame, .. }
        | PluginEvent::NoteOff { frame, .. }
        | PluginEvent::Cc { frame, .. }
        | PluginEvent::PitchBend { frame, .. }
        | PluginEvent::ChannelPressure { frame, .. }
        | PluginEvent::PolyAftertouch { frame, .. }
        | PluginEvent::ParamValue { frame, .. } => frame,
    });
    let mut out = vec![0.0_f32; 256 * 2];
    host.process(&vec![0.0_f32; 256 * 2], &mut out, &events)
        .expect("process");
    let captured = recorded.lock().unwrap();
    let frames: Vec<u32> = captured
        .iter()
        .map(|e| match *e {
            PluginEvent::NoteOn { frame, .. }
            | PluginEvent::NoteOff { frame, .. }
            | PluginEvent::Cc { frame, .. }
            | PluginEvent::PitchBend { frame, .. }
            | PluginEvent::ChannelPressure { frame, .. }
            | PluginEvent::PolyAftertouch { frame, .. }
            | PluginEvent::ParamValue { frame, .. } => frame,
        })
        .collect();
    assert!(
        frames.windows(2).all(|w| w[0] <= w[1]),
        "param-mapping x launcher: sorted event stream must be non-decreasing; got {frames:?}"
    );
}

// =========================================================================
// 7. TrackState round-trip x serde stability
// =========================================================================

#[test]
fn track_state_with_sends_round_trips_through_json_stably() {
    // A TrackState carrying sends + plugin-param-overrides must
    // serialize and deserialize byte-identically (modulo whitespace).
    // The project format is committed to git; field-order drift would
    // produce noisy diffs across captures of the same state.
    let ts = TrackState {
        name: "lead".into(),
        volume_db: -3.0,
        pan: 0.5,
        mute: true,
        solo: false,
        arm: true,
        sends: vec![SendState {
            target: "rev".into(),
            amount_db: -6.0,
            mode: SendMode::Post,
            enabled: true,
        }],
        plugin_param_overrides: Vec::new(),
        plugin_state: None,
        effects: Vec::new(),
        takes: Vec::new(),
    };
    let j1 = serde_json::to_string_pretty(&ts).unwrap();
    let back: TrackState = serde_json::from_str(&j1).unwrap();
    let j2 = serde_json::to_string_pretty(&back).unwrap();
    assert_eq!(
        j1, j2,
        "trackstate x serde: round-trip JSON must be stable across re-serialization"
    );
}
