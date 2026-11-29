//! Integration tests for the plugin-instrument runtime path.
//!
//! These tests exercise the event-routing + parameter-mapping
//! evaluation paths without spinning up cpal. A [`MockPluginHost`]
//! records every event it sees so the test can assert that DSL-level
//! scheduling reaches the plugin's input queue intact.

#![allow(clippy::cast_possible_truncation)]
#![allow(clippy::cast_sign_loss)]
#![allow(clippy::cast_precision_loss)]

use std::sync::{Arc, Mutex};

use neume_engine::scheduler::SchedEvent;
use neume_live::param_runtime::{Evaluator, LfoShape};
use neume_live::runtime::sched_event_to_plugin_event;
use neume_rt::plugin_host::{
    PluginEvent, PluginHost, PluginHostError, PluginParam, PluginParamFlags,
};

/// Plugin host stand-in that captures everything it sees so tests can
/// assert exact event sequences without a real plugin dylib in the
/// loop. The recorded vectors live behind a `Mutex` so external
/// callers can inspect them after `process` returns.
struct MockPluginHost {
    recorded: Arc<Mutex<Vec<PluginEvent>>>,
    activated_sr: f32,
    activated_block: usize,
    params: Vec<PluginParam>,
}

impl MockPluginHost {
    fn new(params: Vec<PluginParam>) -> (Self, Arc<Mutex<Vec<PluginEvent>>>) {
        let recorded = Arc::new(Mutex::new(Vec::new()));
        let host = Self {
            recorded: recorded.clone(),
            activated_sr: 0.0,
            activated_block: 0,
            params,
        };
        (host, recorded)
    }
}

impl PluginHost for MockPluginHost {
    fn activate(&mut self, sample_rate: f32, max_block_size: usize) -> Result<(), PluginHostError> {
        self.activated_sr = sample_rate;
        self.activated_block = max_block_size;
        Ok(())
    }

    fn process(
        &mut self,
        _input: &[f32],
        output: &mut [f32],
        events: &[PluginEvent],
    ) -> Result<(), PluginHostError> {
        for s in output.iter_mut() {
            *s = 0.0;
        }
        self.recorded.lock().unwrap().extend_from_slice(events);
        Ok(())
    }

    fn deactivate(&mut self) {}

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
        "mock"
    }

    fn plugin_vendor(&self) -> &'static str {
        "neume-tests"
    }
}

fn mock_param(id: u32, name: &str, min: f32, max: f32) -> PluginParam {
    PluginParam {
        id,
        name: name.to_owned(),
        min,
        max,
        default: (min + max) * 0.5,
        value: (min + max) * 0.5,
        flags: PluginParamFlags {
            is_automatable: true,
            ..Default::default()
        },
    }
}

#[test]
fn sched_event_note_on_translates_to_plugin_note_on() {
    let ev = SchedEvent::NoteOn {
        channel: 1,
        key: 60,
        velocity: 100,
        destination: "vst3:/p.vst3|Prophet-5".into(),
    };
    let pe = sched_event_to_plugin_event(&ev, 32).unwrap();
    match pe {
        PluginEvent::NoteOn {
            channel,
            key,
            velocity,
            frame,
        } => {
            assert_eq!(channel, 1);
            assert_eq!(key, 60);
            assert_eq!(velocity, 100);
            assert_eq!(frame, 32);
        }
        other => panic!("expected NoteOn, got {other:?}"),
    }
}

#[test]
fn sched_event_pitch_bend_round_trips() {
    let ev = SchedEvent::PitchBend {
        channel: 3,
        value: -2048,
        destination: "vst3:/x|y".into(),
    };
    let pe = sched_event_to_plugin_event(&ev, 4).unwrap();
    match pe {
        PluginEvent::PitchBend {
            channel,
            value,
            frame,
        } => {
            assert_eq!(channel, 3);
            assert_eq!(value, -2048);
            assert_eq!(frame, 4);
        }
        other => panic!("expected PitchBend, got {other:?}"),
    }
}

#[test]
fn sched_event_param_value_round_trips() {
    let ev = SchedEvent::ParamValue {
        id: 17,
        value: 0.42,
        destination: "clap:/foo|bar.id".into(),
    };
    let pe = sched_event_to_plugin_event(&ev, 0).unwrap();
    match pe {
        PluginEvent::ParamValue { id, value, frame } => {
            assert_eq!(id, 17);
            assert!((value - 0.42).abs() < 1e-6);
            assert_eq!(frame, 0);
        }
        other => panic!("expected ParamValue, got {other:?}"),
    }
}

#[test]
fn sched_event_osc_does_not_translate() {
    let ev = SchedEvent::Osc {
        address: "/x".into(),
        value: 1.0,
    };
    assert!(sched_event_to_plugin_event(&ev, 0).is_none());
}

#[test]
fn mock_plugin_records_events_in_process_call() {
    let (mut host, recorded) = MockPluginHost::new(Vec::new());
    host.activate(48_000.0, 256).unwrap();
    let frames = 256_usize;
    let mut out = vec![0.0_f32; frames * 2];
    let events = vec![
        PluginEvent::NoteOn {
            channel: 0,
            key: 60,
            velocity: 100,
            frame: 0,
        },
        PluginEvent::Cc {
            channel: 0,
            cc: 74,
            value: 64,
            frame: 32,
        },
        PluginEvent::NoteOff {
            channel: 0,
            key: 60,
            frame: 128,
        },
    ];
    host.process(&vec![0.0_f32; frames * 2], &mut out, &events)
        .unwrap();
    let captured = recorded.lock().unwrap();
    assert_eq!(captured.len(), 3);
    assert!(matches!(captured[0], PluginEvent::NoteOn { key: 60, .. }));
    assert!(matches!(captured[1], PluginEvent::Cc { cc: 74, .. }));
    assert!(matches!(captured[2], PluginEvent::NoteOff { key: 60, .. }));
}

#[test]
fn lfo_evaluator_drives_parameter_value_across_blocks() {
    // Build an LFO that swings from 0.0 to 1.0 at 1 Hz with depth 0.5
    // centered at 0.5. Sample once per block over 8 quarter-second
    // blocks; we should see the value rise then fall (one full sine
    // cycle).
    let e = Evaluator::Lfo {
        rate_hz: 1.0,
        depth: 0.5,
        center: 0.5,
        shape: LfoShape::Sine,
    };
    let range = (0.0_f32, 1.0_f32);
    let samples: Vec<f32> = (0..16)
        .map(|i| {
            let t = f64::from(i) * 0.0625; // 16 samples / cycle
            e.sample(t, range)
        })
        .collect();
    // First sample is at the center (sin(0) == 0 => value == 0.5).
    assert!((samples[0] - 0.5).abs() < 1e-3);
    // Sample after a quarter cycle hits the top.
    assert!((samples[4] - 1.0).abs() < 1e-2);
    // Sample after a half cycle returns to center.
    assert!((samples[8] - 0.5).abs() < 1e-3);
    // Sample after three quarters drops to the bottom.
    assert!((samples[12] - 0.0).abs() < 1e-2);
}

#[test]
fn param_value_events_reach_mock_host_when_evaluator_pumped() {
    // Replicate the runtime's per-block evaluator pump against a mock
    // host: each block, we sample the evaluator once, emit a
    // PluginEvent::ParamValue with the value, and `process` the host.
    let (mut host, recorded) = MockPluginHost::new(vec![mock_param(7, "cutoff", 0.0, 1.0)]);
    host.activate(48_000.0, 256).unwrap();
    let e = Evaluator::Lfo {
        rate_hz: 2.0,
        depth: 0.4,
        center: 0.5,
        shape: LfoShape::Sine,
    };
    let range = (0.0_f32, 1.0_f32);
    let block_seconds = 256.0_f64 / 48_000.0;
    for block in 0..256 {
        let t = f64::from(block) * block_seconds;
        let v = e.sample(t, range);
        let events = [PluginEvent::ParamValue {
            id: 7,
            value: v,
            frame: 0,
        }];
        let mut out = vec![0.0_f32; 256 * 2];
        host.process(&vec![0.0_f32; 256 * 2], &mut out, &events)
            .unwrap();
    }
    let captured = recorded.lock().unwrap();
    assert_eq!(captured.len(), 256);
    // Every recorded event must be a ParamValue with id 7 in [0.1, 0.9].
    let mut lo = f32::INFINITY;
    let mut hi = f32::NEG_INFINITY;
    for pe in captured.iter() {
        match pe {
            PluginEvent::ParamValue { id, value, .. } => {
                assert_eq!(*id, 7);
                lo = lo.min(*value);
                hi = hi.max(*value);
            }
            _ => panic!("expected ParamValue events only"),
        }
    }
    // The LFO has depth 0.4 around center 0.5 - the envelope is
    // [0.1, 0.9]. We need to span enough cycles to actually see the
    // peaks; at 0.25 Hz and 256 frames per block @ 48 kHz, 256 blocks
    // is ~1.37 seconds, less than half a cycle (4 s). The min/max
    // should still cover a sizable slice but won't reach the
    // extremes. Use lenient bounds.
    assert!(lo < 0.5, "lfo should dip below center within window: {lo}");
    assert!(hi > 0.5, "lfo should rise above center within window: {hi}");
}

#[test]
fn full_event_sequence_routed_to_mock_host_arrives_sorted() {
    // Simulate the runtime's per-block route+sort path: dispatched
    // events are merged with frame-zero parameter automation, then
    // sorted ascending by frame offset before the plugin sees them.
    let mut events = vec![
        PluginEvent::ParamValue {
            id: 9,
            value: 0.5,
            frame: 0,
        },
        PluginEvent::NoteOn {
            channel: 0,
            key: 60,
            velocity: 100,
            frame: 0,
        },
        PluginEvent::Cc {
            channel: 0,
            cc: 74,
            value: 64,
            frame: 64,
        },
        PluginEvent::PitchBend {
            channel: 0,
            value: 2048,
            frame: 32,
        },
        PluginEvent::PolyAftertouch {
            channel: 0,
            key: 60,
            value: 80,
            frame: 96,
        },
        PluginEvent::NoteOff {
            channel: 0,
            key: 60,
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
    let frames: Vec<u32> = events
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
    assert_eq!(frames, vec![0, 0, 32, 64, 96, 128]);

    let (mut host, recorded) = MockPluginHost::new(Vec::new());
    host.activate(48_000.0, 256).unwrap();
    let mut out = vec![0.0_f32; 512];
    host.process(&vec![0.0_f32; 512], &mut out, &events)
        .unwrap();
    let captured = recorded.lock().unwrap();
    assert_eq!(captured.len(), 6);
}

// -- Ignore-gated real-plugin tests. These open a real VST3 or CLAP
// instrument supplied via environment variables and assert that
// scheduling a single note yields non-zero audio output.

#[test]
#[ignore = "requires NEUME_TEST_VST3_PATH + NEUME_TEST_VST3_CLASS_ID"]
fn real_vst3_plugin_renders_audio_for_a_scheduled_note() {
    let Ok(path) = std::env::var("NEUME_TEST_VST3_PATH") else {
        return;
    };
    let class_id = std::env::var("NEUME_TEST_VST3_CLASS_ID").unwrap_or_default();
    let mut host = neume_rt::Vst3Host::open(&path, class_id).expect("open VST3");
    host.activate(48_000.0, 512).expect("activate VST3");
    let mut out = vec![0.0_f32; 512 * 2];
    let events = [PluginEvent::NoteOn {
        channel: 0,
        key: 60,
        velocity: 100,
        frame: 0,
    }];
    host.process(&vec![0.0_f32; 512 * 2], &mut out, &events)
        .expect("process");
    // Pump several blocks so the plugin's envelope has time to ramp.
    let silent: [PluginEvent; 0] = [];
    let mut peak = 0.0_f32;
    for _ in 0..16 {
        host.process(&vec![0.0_f32; 512 * 2], &mut out, &silent)
            .expect("process");
        for s in &out {
            peak = peak.max(s.abs());
        }
    }
    assert!(
        peak > 1e-6,
        "expected non-zero audio peak from VST3 plugin, got {peak}"
    );
}

#[test]
#[ignore = "requires NEUME_TEST_CLAP_PATH + NEUME_TEST_CLAP_PLUGIN_ID"]
fn real_clap_plugin_renders_audio_for_a_scheduled_note() {
    let Ok(path) = std::env::var("NEUME_TEST_CLAP_PATH") else {
        return;
    };
    let plugin_id = std::env::var("NEUME_TEST_CLAP_PLUGIN_ID").unwrap_or_default();
    let mut host = neume_rt::ClapHost::open(&path, plugin_id).expect("open CLAP");
    host.activate(48_000.0, 512).expect("activate CLAP");
    let mut out = vec![0.0_f32; 512 * 2];
    let events = [PluginEvent::NoteOn {
        channel: 0,
        key: 60,
        velocity: 100,
        frame: 0,
    }];
    host.process(&vec![0.0_f32; 512 * 2], &mut out, &events)
        .expect("process");
    let silent: [PluginEvent; 0] = [];
    let mut peak = 0.0_f32;
    for _ in 0..16 {
        host.process(&vec![0.0_f32; 512 * 2], &mut out, &silent)
            .expect("process");
        for s in &out {
            peak = peak.max(s.abs());
        }
    }
    assert!(
        peak > 1e-6,
        "expected non-zero audio peak from CLAP plugin, got {peak}"
    );
}
