//! Edge-case coverage for combined undo / redo sequences.
//!
//! Builds on the per-record inverse-derivation tests inside the
//! `undo` module by exercising multi-step histories: chained
//! undo/redo, redo-tail truncation, ring eviction, the visibility
//! skip, the empty-manager no-op, save-after-undo capture, bounded
//! history memory, and the inverse-
//! free fallback for unmodelled commands.
//!
//! The manager is driven directly so these tests stay deterministic
//! and do not need an audio device.

use neume_live::project::Project;
use neume_live::track::Track;
use neume_live::{
    Command, LivePlugins, SendMode, Session, UndoManager, UndoableCommand, VisibilityCommand,
};

// ---------- Helpers ----------

fn two_track_session() -> Session {
    let mut s = Session::new("t");
    let mut a = Track::midi("a", 1);
    a.volume_db = 0.0;
    s.add_track(a);
    s.add_track(Track::send_return("ret"));
    s
}

fn set_volume_record(track: usize, before: f32, after: f32) -> (UndoableCommand, UndoableCommand) {
    (
        UndoableCommand::SetVolume { track, db: after },
        UndoableCommand::SetVolume { track, db: before },
    )
}

// ---------- 1. Three-in-a-row undo + redo ----------

#[test]
fn undo_three_in_a_row_redo_three_in_a_row() {
    let mut m = UndoManager::new();
    let (a_fwd, a_inv) = set_volume_record(0, 0.0, -3.0);
    let (b_fwd, b_inv) = set_volume_record(0, -3.0, -6.0);
    let (c_fwd, c_inv) = set_volume_record(0, -6.0, -9.0);
    m.push_undoable(a_fwd, a_inv, "A");
    m.push_undoable(b_fwd, b_inv, "B");
    m.push_undoable(c_fwd, c_inv, "C");
    assert_eq!(m.done_len(), 3);

    let undo_c = m.undo().expect("undo C");
    let undo_b = m.undo().expect("undo B");
    let undo_a = m.undo().expect("undo A");
    // The inverses we stored restore the "before" value at each step.
    for (cmd, expected) in [(undo_c, -6.0_f32), (undo_b, -3.0), (undo_a, 0.0)] {
        match cmd {
            Command::SetVolume { db, .. } => {
                assert!(
                    (db - expected).abs() < 1e-6,
                    "expected {expected}, got {db}"
                );
            }
            other => panic!("unexpected {other:?}"),
        }
    }
    assert_eq!(m.done_len(), 0);
    assert_eq!(m.redo_len(), 3);

    let redo_a = m.redo().expect("redo A");
    let redo_b = m.redo().expect("redo B");
    let redo_c = m.redo().expect("redo C");
    for (cmd, expected) in [(redo_a, -3.0_f32), (redo_b, -6.0), (redo_c, -9.0)] {
        match cmd {
            Command::SetVolume { db, .. } => {
                assert!(
                    (db - expected).abs() < 1e-6,
                    "expected {expected}, got {db}"
                );
            }
            other => panic!("unexpected {other:?}"),
        }
    }
    assert_eq!(m.done_len(), 3);
    assert_eq!(m.redo_len(), 0);
}

// ---------- 2. New command after undo truncates redo ----------

#[test]
fn new_command_after_undo_truncates_redo() {
    let mut m = UndoManager::new();
    let (a_fwd, a_inv) = set_volume_record(0, 0.0, -1.0);
    let (b_fwd, b_inv) = set_volume_record(0, -1.0, -2.0);
    let (c_fwd, c_inv) = set_volume_record(0, -2.0, -3.0);
    let (d_fwd, d_inv) = set_volume_record(0, 0.0, -4.0);
    m.push_undoable(a_fwd, a_inv, "A");
    m.push_undoable(b_fwd, b_inv, "B");
    m.push_undoable(c_fwd, c_inv, "C");
    assert!(m.undo().is_some());
    assert_eq!(m.redo_len(), 1);
    m.push_undoable(d_fwd, d_inv, "D");
    assert_eq!(m.redo_len(), 0, "new push must truncate redo");
    assert!(m.redo().is_none(), "redo must be empty after truncation");
}

// ---------- 3. Ring eviction at 100 ----------

#[test]
fn ring_eviction_at_100_drops_oldest() {
    let mut m = UndoManager::with_capacity(100);
    for i in 0..200u32 {
        m.push_undoable(
            UndoableCommand::SetVolume {
                track: 0,
                db: i as f32,
            },
            UndoableCommand::SetVolume {
                track: 0,
                db: (i as f32) - 1.0,
            },
            format!("v{i}"),
        );
    }
    assert_eq!(m.done_len(), 100);
    // After eviction the oldest record is the i=100 push; the
    // remaining 100 undo steps must each return a Command (no panic,
    // no early `None`).
    for expected in (0..100u32).rev() {
        let i = 100 + expected;
        let cmd = m
            .undo()
            .unwrap_or_else(|| panic!("undo step {i} returned None"));
        // The stored inverse for push `i` restores db = i - 1.
        match cmd {
            Command::SetVolume { db, .. } => {
                let want = i as f32 - 1.0;
                assert!(
                    (db - want).abs() < 1e-3,
                    "step {i}: expected {want}, got {db}"
                );
            }
            other => panic!("step {i}: unexpected {other:?}"),
        }
    }
    assert_eq!(m.done_len(), 0);
    // All evicted entries are unrecoverable; nothing more to undo.
    assert!(m.undo().is_none());
}

// ---------- 4. Visibility commands skipped by undo ----------

#[test]
fn visibility_commands_skipped_by_undo() {
    let mut m = UndoManager::new();
    m.push_visibility(VisibilityCommand::Play, "play");
    let (fwd, inv) = set_volume_record(0, 0.0, -7.0);
    m.push_undoable(fwd, inv, "vol -7");
    // `undo` walks past trailing visibility records (none here) and
    // reverses the volume edit; the Play record stays in the log.
    let cmd = m.undo().expect("undo");
    assert!(matches!(
        cmd,
        Command::SetVolume { db, .. } if (db - 0.0).abs() < 1e-6
    ));
    let labels: Vec<String> = m.done_iter().map(|r| r.label().to_owned()).collect();
    assert!(
        labels.iter().any(|l| l == "play"),
        "play kept in log: {labels:?}"
    );
    let kept = labels.len();
    // `Play` was not in the undo chain; another undo is a no-op.
    assert!(m.undo().is_none() || m.done_len() == kept);
}

// ---------- 5. Empty manager is a no-op, not a panic ----------

#[test]
fn bounded_ring_zero_panic_when_empty() {
    let mut m = UndoManager::new();
    assert!(m.undo().is_none());
    assert!(m.redo().is_none());
    assert_eq!(m.done_len(), 0);
    assert_eq!(m.redo_len(), 0);
    // Same for capacity 1 (`with_capacity(0)` coerces up to 1).
    let mut tiny = UndoManager::with_capacity(0);
    assert_eq!(tiny.capacity(), 1);
    assert!(tiny.undo().is_none());
    assert!(tiny.redo().is_none());
}

// ---------- 7. Redo on a pristine manager is a no-op ----------

#[test]
fn redo_after_pristine_load_is_noop() {
    let mut m = UndoManager::new();
    assert!(m.redo().is_none(), "fresh manager has nothing to redo");
    // Even after a single push (no undo), redo stays empty.
    let (fwd, inv) = set_volume_record(0, 0.0, -3.0);
    m.push_undoable(fwd, inv, "v");
    assert!(m.redo().is_none());
}

// ---------- 8. Undo then save captures the post-undo state ----------

#[test]
fn undo_then_save_project_captures_undone_state() {
    // Simulate two undoable edits on a session, then undo the most
    // recent, then capture a Project from the resulting session. The
    // captured state must reflect the state after the undo (the
    // intermediate world). The session here stands in for the
    // audio-thread world the runtime would normally hold.
    let mut session = two_track_session();
    // Step A: set volume to -3 (forward).
    let prior_a = session.tracks[0].volume_db;
    session.tracks[0].volume_db = -3.0;
    // Step B: set volume to -6 (forward).
    let prior_b = session.tracks[0].volume_db;
    session.tracks[0].volume_db = -6.0;

    let mut m = UndoManager::new();
    m.push_undoable(
        UndoableCommand::SetVolume { track: 0, db: -3.0 },
        UndoableCommand::SetVolume {
            track: 0,
            db: prior_a,
        },
        "A",
    );
    m.push_undoable(
        UndoableCommand::SetVolume { track: 0, db: -6.0 },
        UndoableCommand::SetVolume {
            track: 0,
            db: prior_b,
        },
        "B",
    );

    // Undo B: the inverse restores the world to the post-A state.
    let undo_b = m.undo().expect("undo B");
    match undo_b {
        Command::SetVolume { db, .. } => {
            session.tracks[0].volume_db = db;
            assert!((db - prior_b).abs() < 1e-6, "undo restores post-A volume");
        }
        other => panic!("unexpected {other:?}"),
    }

    // Capture the project from the post-undo session.
    let plugins = LivePlugins::empty_for(session.tracks.len());
    let p = Project::from_session(&session, &plugins, "piece.neu", "abc");
    assert!(
        (p.tracks[0].volume_db - (-3.0)).abs() < 1e-6,
        "saved project must reflect post-undo (post-A) state, got {}",
        p.tracks[0].volume_db
    );
}

// ---------- 8. History remains bounded ----------

#[test]
fn command_history_remains_bounded() {
    let capacity = 10;
    let mut m = UndoManager::with_capacity(capacity);
    for i in 0..100usize {
        m.push_undoable(
            UndoableCommand::SetVolume {
                track: 0,
                db: i as f32,
            },
            UndoableCommand::SetVolume {
                track: 0,
                db: i.saturating_sub(1) as f32,
            },
            format!("volume {i}"),
        );
    }
    assert_eq!(
        m.done_len(),
        capacity,
        "ring is capped at {capacity} entries regardless of push count"
    );
    assert!(matches!(m.undo(), Some(Command::SetVolume { .. })));
    assert!(matches!(m.redo(), Some(Command::SetVolume { .. })));
}

// ---------- 9. Inverseless commands fall through visibility ----------

#[test]
fn command_with_no_inverse_falls_to_visibility() {
    // Quit and application-level audio reconfiguration are not modelled in `UndoableCommand`;
    // they live on the visibility lane. Recording them must not
    // disturb the undo chain.
    let mut m = UndoManager::new();
    let (fwd, inv) = set_volume_record(0, 0.0, -3.0);
    m.push_undoable(fwd, inv, "vol -3");
    // Transport / non-undoable mutations: every variant on
    // `VisibilityCommand` is treated identically by the manager.
    m.push_visibility(VisibilityCommand::Play, "play");
    m.push_visibility(VisibilityCommand::Stop, "stop");
    m.push_visibility(VisibilityCommand::Rewind, "rewind");
    m.push_visibility(VisibilityCommand::SetBpm(132.0), "bpm 132");
    m.push_visibility(
        VisibilityCommand::SetMeter {
            beats_per_bar: 5,
            beat_unit: 4,
        },
        "meter 5/4",
    );
    m.push_visibility(VisibilityCommand::FireCue("verse".into()), "cue verse");
    m.push_visibility(
        VisibilityCommand::SetSynthProgram {
            channel: 1,
            preset: "epiano".into(),
        },
        "synth epiano",
    );
    // Undo skips every visibility record and reverses the volume edit.
    let cmd = m.undo().expect("undo");
    assert!(matches!(
        cmd,
        Command::SetVolume { db, .. } if (db - 0.0).abs() < 1e-6
    ));
    // Visibility records remain in the log (so `:undo-list` shows
    // them) but they were not undone.
    let labels: Vec<&str> = m.done_iter().map(neume_live::EditRecord::label).collect();
    for want in [
        "play",
        "stop",
        "rewind",
        "bpm 132",
        "meter 5/4",
        "cue verse",
        "synth epiano",
    ] {
        assert!(labels.contains(&want), "missing {want} in {labels:?}");
    }
}

// ---------- Sanity: AddSend, SendMode used in record helpers ----------

#[test]
fn add_send_records_round_trip_through_manager() {
    let mut m = UndoManager::new();
    m.push_undoable(
        UndoableCommand::AddSend {
            track: 0,
            target: 1,
            amount_db: -6.0,
            mode: SendMode::Post,
        },
        UndoableCommand::RemoveSend {
            track: 0,
            send_index: 0,
        },
        "add send",
    );
    let undo = m.undo().expect("undo");
    match undo {
        Command::RemoveSend { track, send_index } => {
            assert_eq!((track, send_index), (0, 0));
        }
        other => panic!("unexpected {other:?}"),
    }
    let redo = m.redo().expect("redo");
    match redo {
        Command::AddSend {
            track,
            target,
            mode,
            ..
        } => {
            assert_eq!((track, target), (0, 1));
            assert!(matches!(mode, SendMode::Post));
        }
        other => panic!("unexpected {other:?}"),
    }
}
