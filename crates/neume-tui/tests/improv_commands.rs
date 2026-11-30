//! Improv-mode `:` commands that operate on transport snapshot
//! state without requiring a live audio runtime.

#[path = "e2e_harness.rs"]
mod harness;

use harness::E2eApp;
use neume_tui::bridge::live::Command;

fn fresh() -> E2eApp {
    E2eApp::new(140, 40)
}

// ---------------------------------------------------------------------------
// :bpm
// ---------------------------------------------------------------------------

#[test]
fn bpm_command_sets_transport_bpm() {
    let mut h = fresh();
    h.run_command("bpm 96");
    assert!((h.app_mut().snapshot.effective_bpm() - 96.0).abs() < 1e-6);
}

#[test]
fn bpm_command_accepts_floating_point() {
    let mut h = fresh();
    h.run_command("bpm 123.4");
    assert!((h.app_mut().snapshot.effective_bpm() - 123.4).abs() < 1e-6);
}

#[test]
fn bpm_command_without_arg_surfaces_error() {
    let mut h = fresh();
    let before = h.app_mut().snapshot.effective_bpm();
    let before_msgs = h.app_mut().snapshot.messages.len();
    h.run_command("bpm");
    // Bpm unchanged; an error message posted.
    assert!((h.app_mut().snapshot.effective_bpm() - before).abs() < 1e-6);
    assert!(h.app_mut().snapshot.messages.len() > before_msgs);
}

#[test]
fn bpm_command_rejects_non_numeric_arg() {
    let mut h = fresh();
    let before = h.app_mut().snapshot.effective_bpm();
    h.run_command("bpm fast");
    // Bpm unchanged.
    assert!((h.app_mut().snapshot.effective_bpm() - before).abs() < 1e-6);
}

// ---------------------------------------------------------------------------
// :meter
// ---------------------------------------------------------------------------

#[test]
fn meter_command_sets_beats_per_bar_and_unit() {
    let mut h = fresh();
    h.run_command("meter 7/8");
    assert_eq!(h.app_mut().snapshot.transport.beats_per_bar, 7);
    assert_eq!(h.app_mut().snapshot.transport.beat_unit, 8);
}

#[test]
fn meter_command_accepts_standard_4_4() {
    let mut h = fresh();
    h.run_command("meter 4/4");
    assert_eq!(h.app_mut().snapshot.transport.beats_per_bar, 4);
    assert_eq!(h.app_mut().snapshot.transport.beat_unit, 4);
}

#[test]
fn meter_command_without_slash_surfaces_error() {
    let mut h = fresh();
    let before_msgs = h.app_mut().snapshot.messages.len();
    h.run_command("meter notaratio");
    assert!(h.app_mut().snapshot.messages.len() > before_msgs);
}

#[test]
fn meter_command_rejects_non_numeric_components() {
    let mut h = fresh();
    let before = h.app_mut().snapshot.transport.beats_per_bar;
    h.run_command("meter a/b");
    assert_eq!(h.app_mut().snapshot.transport.beats_per_bar, before);
}

// ---------------------------------------------------------------------------
// :quantize
// ---------------------------------------------------------------------------

#[test]
fn quantize_command_accepts_none() {
    let mut h = fresh();
    h.run_command("quantize none");
    // Successful; no error message added relative to baseline.
}

#[test]
fn quantize_command_accepts_one_fourth() {
    let mut h = fresh();
    h.run_command("quantize 1/4");
}

#[test]
fn quantize_command_accepts_one_sixteenth() {
    let mut h = fresh();
    h.run_command("quantize 1/16");
}

#[test]
fn quantize_command_rejects_invalid_arg() {
    let mut h = fresh();
    let before_msgs = h.app_mut().snapshot.messages.len();
    h.run_command("quantize banana");
    assert!(h.app_mut().snapshot.messages.len() > before_msgs);
}

// ---------------------------------------------------------------------------
// :mute / :solo / :vol / :pan
// ---------------------------------------------------------------------------

#[test]
fn mute_command_without_track_arg_surfaces_error() {
    let mut h = fresh();
    let before_msgs = h.app_mut().snapshot.messages.len();
    h.run_command("mute");
    assert!(h.app_mut().snapshot.messages.len() > before_msgs);
}

#[test]
fn solo_command_without_track_arg_surfaces_error() {
    let mut h = fresh();
    let before_msgs = h.app_mut().snapshot.messages.len();
    h.run_command("solo");
    assert!(h.app_mut().snapshot.messages.len() > before_msgs);
}

#[test]
fn vol_command_requires_two_args() {
    let mut h = fresh();
    let before_msgs = h.app_mut().snapshot.messages.len();
    h.run_command("vol kick");
    assert!(h.app_mut().snapshot.messages.len() > before_msgs);
}

#[test]
fn pan_command_requires_two_args() {
    let mut h = fresh();
    let before_msgs = h.app_mut().snapshot.messages.len();
    h.run_command("pan kick");
    assert!(h.app_mut().snapshot.messages.len() > before_msgs);
}

// ---------------------------------------------------------------------------
// Transport commands
// ---------------------------------------------------------------------------

#[test]
fn play_command_does_not_panic() {
    let mut h = fresh();
    h.run_command("play");
}

#[test]
fn stop_command_does_not_panic() {
    let mut h = fresh();
    h.run_command("stop");
}

#[test]
fn rewind_command_resets_transport_tick() {
    let mut h = fresh();
    h.app_mut().snapshot.request_transport_tick(12345);
    h.run_command("rewind");
    assert_eq!(h.app_mut().snapshot.effective_transport_tick(), 0);
}

#[test]
fn tap_command_does_not_panic() {
    let mut h = fresh();
    h.run_command("tap");
}

#[test]
fn rec_arm_and_disarm_are_idempotent() {
    let mut h = fresh();
    h.load_source("voice kick on drums = \"bd ~ bd ~\"\n");
    while h.app_mut().command_rx.try_recv().is_ok() {}
    let track = h
        .app()
        .snapshot
        .session
        .as_ref()
        .unwrap()
        .tracks
        .iter()
        .position(|track| track.name == "kick")
        .unwrap();

    h.run_command("rec disarm kick");
    assert!(h.app_mut().command_rx.try_recv().is_err());
    assert!(!h.app().snapshot.track_states[track].armed);

    h.run_command("rec arm kick");
    assert!(matches!(
        h.app_mut().command_rx.try_recv(),
        Ok(Command::ToggleArm { track: queued }) if queued == track
    ));
    assert!(h.app().snapshot.track_states[track].armed);

    h.run_command("rec arm kick");
    assert!(h.app_mut().command_rx.try_recv().is_err());
    assert!(h.app().snapshot.track_states[track].armed);

    h.run_command("rec disarm kick");
    assert!(matches!(
        h.app_mut().command_rx.try_recv(),
        Ok(Command::ToggleArm { track: queued }) if queued == track
    ));
    assert!(!h.app().snapshot.track_states[track].armed);

    h.run_command("rec disarm kick");
    assert!(h.app_mut().command_rx.try_recv().is_err());
    assert!(!h.app().snapshot.track_states[track].armed);
}
