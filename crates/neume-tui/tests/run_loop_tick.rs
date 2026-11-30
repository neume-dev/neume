//! Coverage for the single run-loop tick body (`App::run_tick`), the
//! periodic work the run loop performs on every 33 ms tick. The binary
//! drives exactly one loop (`App::run`), whose tick arm delegates to
//! `run_tick`; these tests exercise that body directly so the monitor
//! rings, plugin discovery, and project-drift throttle stay wired.

use std::time::{Duration, Instant, SystemTime};

use ringbuf::HeapRb;
use ringbuf::traits::{Producer, Split};

use neume_core::ticks::Ticks;
use neume_engine::scheduler::SchedEvent;
use neume_live::MonitorEvent;
use neume_tui::App;

/// A single tick drains the waveform scope ring: samples the audio
/// thread pushed become visible in the scope's rolling window.
#[test]
fn run_tick_drains_scope_ring() {
    let mut app = App::new();

    let rb = HeapRb::<f32>::new(16);
    let (mut prod, cons) = Split::split(rb);
    app.scope.set_master_consumer(cons);
    // Four interleaved samples: L, R, L, R.
    for v in [0.1_f32, 0.2, 0.3, 0.4] {
        let _ = prod.try_push(v);
    }
    assert_eq!(app.scope.ring_len_l(), 0);
    assert_eq!(app.scope.ring_len_r(), 0);

    app.run_tick();

    assert_eq!(app.scope.ring_len_l(), 2);
    assert_eq!(app.scope.ring_len_r(), 2);
}

/// A single tick drains the MIDI-monitor ring: dispatched events the
/// audio thread pushed become visible in the monitor's event log.
#[test]
fn run_tick_drains_midi_monitor_ring() {
    let mut app = App::new();

    let rb = HeapRb::<MonitorEvent>::new(8);
    let (mut prod, cons) = Split::split(rb);
    app.midi_monitor.set_consumer(cons);
    let _ = prod.try_push(MonitorEvent {
        tick: Ticks::from(0_i64),
        frame_offset: 0,
        wall_clock: SystemTime::UNIX_EPOCH,
        source_track: Some(0),
        source_name: "kick".into(),
        destination: "synth:drums".into(),
        event: SchedEvent::NoteOn {
            channel: 9,
            key: 36,
            velocity: 100,
            destination: "synth:drums".into(),
        },
    });
    assert!(app.midi_monitor.events.is_empty());

    app.run_tick();

    assert_eq!(app.midi_monitor.events.len(), 1);
}

/// Project drift is checked at most once per second. With the last
/// check pushed into the past, the first tick performs the check and
/// stamps `last_drift_check`; a second immediate tick is inside the
/// one-second window and leaves the stamp untouched.
#[test]
fn run_tick_throttles_project_drift_to_once_per_second() {
    let mut app = App::new();

    let stale = Instant::now()
        .checked_sub(Duration::from_secs(2))
        .expect("clock far enough from boot to subtract two seconds");
    app.last_drift_check = stale;

    app.run_tick();
    let after_first = app.last_drift_check;
    assert!(
        after_first > stale,
        "the first tick past the one-second window performs the drift check and re-stamps last_drift_check"
    );

    app.run_tick();
    assert_eq!(
        app.last_drift_check, after_first,
        "a second tick inside the one-second window does not re-check drift"
    );
}
