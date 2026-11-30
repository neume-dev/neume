//! Happy-path coverage for commands that require an active session
//! with named tracks: `:mute`, `:solo`, `:vol`, `:pan`, `:send`,
//! `:send-add`, `:send-remove`, `:send-mode`, `:send-enable`, and the
//! `:group` family. Each test loads a multi-voice DSL program (which
//! populates `app.snapshot.session` with real tracks), runs the
//! command, then drains the command channel to assert the correct
//! [`Command`] variant was enqueued for the audio thread.
//!
//! These tests intentionally do not boot a [`LiveRuntime`]; the
//! `command_rx` half stays attached to the app and we drain it
//! directly. That keeps the suite hermetic and free of audio-device
//! side effects.
//!
//! Error-path coverage lives in `send_commands.rs`, `improv_commands.rs`,
//! and `group_commands.rs`; this file is strictly the happy paths.

#[path = "e2e_harness.rs"]
mod harness;

use std::sync::Arc;

use crossterm::event::KeyCode;
use harness::{E2eApp, k};
use neume_live::session::Group;
use neume_tui::bridge::live::Command;

/// Seed a group into the snapshot session so name → index lookups
/// resolve without waiting for the audio thread's telemetry refresh
/// (which is what populates `session.groups` in production).
fn seed_group(h: &mut E2eApp, name: &str, members: &[&str]) {
    let session = h
        .app_mut()
        .snapshot
        .session
        .as_mut()
        .expect("session loaded");
    let session = Arc::make_mut(session);
    session.groups.push(Group::vca(
        name.to_owned(),
        members.iter().map(|s| (*s).to_owned()).collect(),
    ));
}

const MULTI_VOICE: &str = "@bpm 110\n\
voice kick  on drums = \"bd ~ bd ~\"\n\
voice snare on drums = \"~ sn ~ sn\"\n\
voice hat   on drums = \"hh hh hh hh\"\n\
section 'A' bars 0..4 voices [kick, snare, hat]\n";

fn fresh_with_session() -> E2eApp {
    let mut h = E2eApp::new(140, 40);
    h.load_source(MULTI_VOICE);
    // Sanity check: tracks really did land in the snapshot.
    assert!(
        h.app()
            .snapshot
            .session
            .as_ref()
            .is_some_and(|s| !s.tracks.is_empty()),
        "fixture failed to populate session.tracks",
    );
    h
}

/// Drain every queued [`Command`] from the app's rx half.
fn drain(h: &mut E2eApp) -> Vec<Command> {
    let mut out = Vec::new();
    while let Ok(cmd) = h.app_mut().command_rx.try_recv() {
        out.push(cmd);
    }
    out
}

/// Track-index lookup by name on the loaded session.
fn track_index(h: &E2eApp, name: &str) -> usize {
    h.app()
        .snapshot
        .session
        .as_ref()
        .expect("session")
        .tracks
        .iter()
        .position(|t| t.name == name)
        .unwrap_or_else(|| panic!("no track `{name}` in fixture"))
}

// ---------------------------------------------------------------------------
// :mute / :solo
// ---------------------------------------------------------------------------

#[test]
fn mute_with_track_name_enqueues_toggle_mute_for_that_track() {
    let mut h = fresh_with_session();
    let kick = track_index(&h, "kick");
    let _ = drain(&mut h); // discard initial LoadProgram
    h.run_command("mute kick");
    let cmds = drain(&mut h);
    assert!(
        cmds.iter()
            .any(|c| matches!(c, Command::ToggleMute { track } if *track == kick)),
        "expected ToggleMute {{ track: {kick} }}; got: {cmds:?}",
    );
}

#[test]
fn solo_with_track_index_enqueues_toggle_solo() {
    let mut h = fresh_with_session();
    let _ = drain(&mut h);
    h.run_command("solo 1");
    let cmds = drain(&mut h);
    assert!(
        cmds.iter()
            .any(|c| matches!(c, Command::ToggleSolo { track: 1 })),
        "expected ToggleSolo {{ track: 1 }}; got: {cmds:?}",
    );
}

// ---------------------------------------------------------------------------
// :vol / :pan
// ---------------------------------------------------------------------------

#[test]
fn vol_with_db_enqueues_set_volume() {
    let mut h = fresh_with_session();
    let kick = track_index(&h, "kick");
    let _ = drain(&mut h);
    h.run_command("vol kick -6");
    let cmds = drain(&mut h);
    assert!(
        cmds.iter().any(|c| matches!(
            c,
            Command::SetVolume { track, db } if *track == kick && (*db - -6.0).abs() < 1e-6,
        )),
        "expected SetVolume {{ track: {kick}, db: -6 }}; got: {cmds:?}",
    );
}

#[test]
fn pan_enqueues_set_pan_clamped_to_unit_interval() {
    let mut h = fresh_with_session();
    let snare = track_index(&h, "snare");
    let _ = drain(&mut h);
    // Out-of-range pan should be clamped by the handler.
    h.run_command("pan snare 2.5");
    let cmds = drain(&mut h);
    assert!(
        cmds.iter().any(|c| matches!(
            c,
            Command::SetPan { track, pan } if *track == snare && (*pan - 1.0).abs() < 1e-6,
        )),
        "expected SetPan {{ track: {snare}, pan: 1.0 }} (clamped); got: {cmds:?}",
    );
}

#[test]
fn pan_with_in_range_value_preserves_value() {
    let mut h = fresh_with_session();
    let hat = track_index(&h, "hat");
    let _ = drain(&mut h);
    h.run_command("pan hat -0.3");
    let cmds = drain(&mut h);
    assert!(
        cmds.iter().any(|c| matches!(
            c,
            Command::SetPan { track, pan } if *track == hat && (*pan - -0.3).abs() < 1e-6,
        )),
        "expected SetPan {{ track: {hat}, pan: -0.3 }}; got: {cmds:?}",
    );
}

// ---------------------------------------------------------------------------
// improv nudges (+ / - / , / .) against the UI-side mixer mirror
// ---------------------------------------------------------------------------

/// Collect the `(track, db)` of every enqueued `SetVolume` command.
fn set_volumes(cmds: &[Command]) -> Vec<(usize, f32)> {
    cmds.iter()
        .filter_map(|c| match c {
            Command::SetVolume { track, db } => Some((*track, *db)),
            _ => None,
        })
        .collect()
}

#[test]
fn repeated_volume_nudge_accumulates_monotonically() {
    let mut h = fresh_with_session();
    // Enter improv mode; '+' then routes to the volume nudge handler.
    h.press(&k(KeyCode::F(2)));
    let _ = drain(&mut h);
    for _ in 0..5 {
        h.press(&k(KeyCode::Char('+')));
    }
    let cmds = drain(&mut h);
    let vols = set_volumes(&cmds);
    assert_eq!(
        vols.len(),
        5,
        "expected five SetVolume commands; got: {cmds:?}",
    );
    let track = vols[0].0;
    // The base fader is the value before the first bump.
    let base = vols[0].1 - 1.0;
    for (i, (t, db)) in vols.iter().enumerate() {
        assert_eq!(*t, track, "all bumps target the same track");
        let want = base + (i as f32 + 1.0);
        assert!(
            (db - want).abs() < 1e-6,
            "step {i}: want {want}, got {db}; all={vols:?}",
        );
    }
    // The UI-side mirror reflects the accumulated value immediately,
    // before any runtime round-trip.
    let mirror = h.app().snapshot.track_states[track].volume_db;
    assert!(
        (mirror - (base + 5.0)).abs() < 1e-6,
        "mirror {mirror} did not reach base+5 ({})",
        base + 5.0,
    );
}

#[test]
fn repeated_negative_volume_nudge_decrements_monotonically() {
    let mut h = fresh_with_session();
    h.press(&k(KeyCode::F(2)));
    let _ = drain(&mut h);
    for _ in 0..3 {
        h.press(&k(KeyCode::Char('-')));
    }
    let cmds = drain(&mut h);
    let vols = set_volumes(&cmds);
    assert_eq!(
        vols.len(),
        3,
        "expected three SetVolume commands; got: {cmds:?}"
    );
    let base = vols[0].1 + 1.0;
    for (i, (_, db)) in vols.iter().enumerate() {
        let want = base - (i as f32 + 1.0);
        assert!(
            (db - want).abs() < 1e-6,
            "step {i}: want {want}, got {db}; all={vols:?}",
        );
    }
}

#[test]
fn pan_nudge_clamps_mirrored_value_to_unit_interval() {
    let mut h = fresh_with_session();
    h.press(&k(KeyCode::F(2)));
    let _ = drain(&mut h);
    // '.' nudges pan by +0.05; enough presses drive it past 1.0.
    for _ in 0..40 {
        h.press(&k(KeyCode::Char('.')));
    }
    let cmds = drain(&mut h);
    let last_pan = cmds
        .iter()
        .rev()
        .find_map(|c| match c {
            Command::SetPan { pan, .. } => Some(*pan),
            _ => None,
        })
        .expect("at least one SetPan command");
    assert!(
        (last_pan - 1.0).abs() < 1e-6,
        "pan not clamped to 1.0: {last_pan}",
    );
    let track = cmds
        .iter()
        .find_map(|c| match c {
            Command::SetPan { track, .. } => Some(*track),
            _ => None,
        })
        .expect("a SetPan command with a track");
    let mirror = h.app().snapshot.track_states[track].pan;
    assert!(
        (mirror - 1.0).abs() < 1e-6,
        "mirrored pan not clamped: {mirror}",
    );
}

// ---------------------------------------------------------------------------
// :send family
// ---------------------------------------------------------------------------

#[test]
fn send_add_enqueues_add_send_with_default_post_mode() {
    let mut h = fresh_with_session();
    let src = track_index(&h, "kick");
    let dst = track_index(&h, "snare");
    let _ = drain(&mut h);
    h.run_command("send-add kick snare -12");
    let cmds = drain(&mut h);
    assert!(
        cmds.iter().any(|c| matches!(
            c,
            Command::AddSend { track, target, amount_db, mode }
            if *track == src
                && *target == dst
                && (*amount_db - -12.0).abs() < 1e-6
                && matches!(mode, neume_live::SendMode::Post),
        )),
        "expected AddSend post-mode; got: {cmds:?}",
    );
}

#[test]
fn send_add_with_pre_argument_selects_pre_mode() {
    let mut h = fresh_with_session();
    let _ = drain(&mut h);
    h.run_command("send-add kick snare -9 pre");
    let cmds = drain(&mut h);
    assert!(
        cmds.iter().any(|c| matches!(
            c,
            Command::AddSend { mode, .. } if matches!(mode, neume_live::SendMode::Pre),
        )),
        "expected AddSend pre-mode; got: {cmds:?}",
    );
}

#[test]
fn send_adjust_enqueues_set_send_amount() {
    let mut h = fresh_with_session();
    let kick = track_index(&h, "kick");
    let _ = drain(&mut h);
    h.run_command("send kick 0 -3");
    let cmds = drain(&mut h);
    assert!(
        cmds.iter().any(|c| matches!(
            c,
            Command::SetSendAmount { track, send_index: 0, amount_db }
            if *track == kick && (*amount_db - -3.0).abs() < 1e-6,
        )),
        "expected SetSendAmount {{ track: {kick}, send_index: 0, amount_db: -3 }}; got: {cmds:?}",
    );
}

#[test]
fn send_adjust_off_keyword_maps_to_negative_infinity() {
    let mut h = fresh_with_session();
    let _ = drain(&mut h);
    h.run_command("send kick 0 off");
    let cmds = drain(&mut h);
    assert!(
        cmds.iter().any(|c| matches!(
            c,
            Command::SetSendAmount { amount_db, .. } if amount_db.is_infinite() && amount_db.is_sign_negative(),
        )),
        "expected SetSendAmount with -inf dB; got: {cmds:?}",
    );
}

#[test]
fn send_remove_enqueues_remove_send() {
    let mut h = fresh_with_session();
    let kick = track_index(&h, "kick");
    let _ = drain(&mut h);
    h.run_command("send-remove kick 2");
    let cmds = drain(&mut h);
    assert!(
        cmds.iter().any(|c| matches!(
            c,
            Command::RemoveSend { track, send_index: 2 } if *track == kick,
        )),
        "expected RemoveSend; got: {cmds:?}",
    );
}

#[test]
fn send_mode_enqueues_set_send_mode() {
    let mut h = fresh_with_session();
    let _ = drain(&mut h);
    h.run_command("send-mode kick 0 pre");
    let cmds = drain(&mut h);
    assert!(
        cmds.iter().any(|c| matches!(
            c,
            Command::SetSendMode { send_index: 0, mode, .. }
            if matches!(mode, neume_live::SendMode::Pre),
        )),
        "expected SetSendMode pre; got: {cmds:?}",
    );
}

#[test]
fn send_enable_on_enqueues_enabled_true() {
    let mut h = fresh_with_session();
    let _ = drain(&mut h);
    h.run_command("send-enable kick 0 on");
    let cmds = drain(&mut h);
    assert!(
        cmds.iter().any(|c| matches!(
            c,
            Command::SetSendEnabled {
                send_index: 0,
                enabled: true,
                ..
            },
        )),
        "expected SetSendEnabled enabled=true; got: {cmds:?}",
    );
}

#[test]
fn send_enable_off_enqueues_enabled_false() {
    let mut h = fresh_with_session();
    let _ = drain(&mut h);
    h.run_command("send-enable kick 0 off");
    let cmds = drain(&mut h);
    assert!(
        cmds.iter().any(|c| matches!(
            c,
            Command::SetSendEnabled {
                send_index: 0,
                enabled: false,
                ..
            },
        )),
        "expected SetSendEnabled enabled=false; got: {cmds:?}",
    );
}

// ---------------------------------------------------------------------------
// :group family
// ---------------------------------------------------------------------------

#[test]
fn group_new_enqueues_add_group() {
    let mut h = fresh_with_session();
    let _ = drain(&mut h);
    h.run_command("group new drums kick,snare,hat");
    let cmds = drain(&mut h);
    assert!(
        cmds.iter().any(|c| matches!(c, Command::AddGroup { .. })),
        "expected AddGroup; got: {cmds:?}",
    );
}

#[test]
fn group_vol_enqueues_set_group_volume() {
    let mut h = fresh_with_session();
    seed_group(&mut h, "drums", &["kick", "snare", "hat"]);
    let _ = drain(&mut h);
    h.run_command("group vol drums -4");
    let cmds = drain(&mut h);
    assert!(
        cmds.iter().any(|c| matches!(
            c,
            Command::SetGroupVolume { db, .. } if (*db - -4.0).abs() < 1e-6,
        )),
        "expected SetGroupVolume db=-4; got: {cmds:?}",
    );
}

#[test]
fn group_pan_enqueues_set_group_pan() {
    let mut h = fresh_with_session();
    seed_group(&mut h, "drums", &["kick", "snare", "hat"]);
    let _ = drain(&mut h);
    h.run_command("group pan drums 0.4");
    let cmds = drain(&mut h);
    assert!(
        cmds.iter().any(|c| matches!(
            c,
            Command::SetGroupPan { pan, .. } if (*pan - 0.4).abs() < 1e-6,
        )),
        "expected SetGroupPan pan=0.4; got: {cmds:?}",
    );
}

#[test]
fn group_mute_enqueues_toggle_group_mute() {
    let mut h = fresh_with_session();
    seed_group(&mut h, "drums", &["kick", "snare", "hat"]);
    let _ = drain(&mut h);
    h.run_command("group mute drums");
    let cmds = drain(&mut h);
    assert!(
        cmds.iter()
            .any(|c| matches!(c, Command::ToggleGroupMute { .. })),
        "expected ToggleGroupMute; got: {cmds:?}",
    );
}

#[test]
fn group_solo_enqueues_toggle_group_solo() {
    let mut h = fresh_with_session();
    seed_group(&mut h, "drums", &["kick", "snare", "hat"]);
    let _ = drain(&mut h);
    h.run_command("group solo drums");
    let cmds = drain(&mut h);
    assert!(
        cmds.iter()
            .any(|c| matches!(c, Command::ToggleGroupSolo { .. })),
        "expected ToggleGroupSolo; got: {cmds:?}",
    );
}

#[test]
fn group_remove_enqueues_remove_group() {
    let mut h = fresh_with_session();
    seed_group(&mut h, "drums", &["kick", "snare", "hat"]);
    let _ = drain(&mut h);
    h.run_command("group rm drums");
    let cmds = drain(&mut h);
    assert!(
        cmds.iter()
            .any(|c| matches!(c, Command::RemoveGroup { .. })),
        "expected RemoveGroup; got: {cmds:?}",
    );
}
