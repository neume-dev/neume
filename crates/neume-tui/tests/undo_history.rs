//! Coverage tests for source-buffer history + command-level undo
//! integration on `App`.
//!
//! These tests avoid spinning up a live runtime (which would open
//! cpal) so they focus on the App-side ring + classification logic.
//! End-to-end runtime undo round-trips are covered in
//! `neume-live`'s `undo` module unit tests.

use crossterm::event::{KeyCode, KeyModifiers};
use neume_tui::App;
use neume_tui::event::{key, key_mod};
use tui_textarea::TextArea;

#[test]
fn checkpoint_dedup_ignores_unchanged_buffer() {
    let mut app = App::new();
    app.source = TextArea::from(vec!["voice v on s = \"60\"".to_owned()]);
    app.checkpoint_source("first");
    app.checkpoint_source("second");
    // The second snapshot was a no-op because the buffer did not
    // change between calls.
    assert_eq!(app.source_history().len(), 1);
    assert_eq!(app.source_history().back().unwrap().label, "first");
}

#[test]
fn checkpoint_ring_caps_at_capacity() {
    let mut app = App::new();
    for i in 0..40 {
        app.source = TextArea::from(vec![format!("// snapshot {i}")]);
        app.checkpoint_source(format!("ckpt {i}"));
    }
    assert_eq!(app.source_history().len(), 32);
    // Oldest retained is the one written after 8 evictions.
    assert_eq!(app.source_history().front().unwrap().label, "ckpt 8");
}

#[test]
fn undo_buffer_restores_previous_snapshot() {
    let mut app = App::new();
    app.source = TextArea::from(vec!["v1".to_owned()]);
    app.checkpoint_source("v1");
    app.source = TextArea::from(vec!["v2".to_owned()]);
    app.checkpoint_source("v2");
    app.source = TextArea::from(vec!["v3-unsaved".to_owned()]);
    // Pop most recent: jumps to v2.
    assert_eq!(app.undo_buffer().unwrap(), "v2");
    assert_eq!(app.current_source(), "v2");
    // Pop again: jumps to v1.
    assert_eq!(app.undo_buffer().unwrap(), "v1");
    assert_eq!(app.current_source(), "v1");
    // Ring empty.
    assert!(app.undo_buffer().is_none());
}

#[test]
fn checkpoint_seeded_on_load_buffer() {
    let mut app = App::new();
    app.load_buffer("scratch", "voice kick on drums = \"bd ~\"\n")
        .unwrap();
    // `load_buffer` records the as-loaded buffer as the initial
    // checkpoint so the user can revert future edits.
    assert!(!app.source_history().is_empty());
    assert_eq!(app.source_history().front().unwrap().label, "load");
}

#[test]
fn undo_command_with_no_runtime_reports_status() {
    let mut app = App::new();
    let before_len = app.snapshot.messages.len();
    assert!(!app.undo_command());
    // A status message was pushed describing the no-runtime path.
    assert!(app.snapshot.messages.len() > before_len);
}

#[test]
fn meta_z_routes_to_undo_command_handler() {
    let mut app = App::new();
    // No runtime is wired, so the call short-circuits with a status
    // message; the test just asserts the binding is wired so the key
    // is not consumed elsewhere (e.g. as a literal `z` insertion).
    let before_text = app.source.lines().join("\n");
    app.handle_event(&key_mod(KeyCode::Char('z'), KeyModifiers::ALT));
    let after_text = app.source.lines().join("\n");
    assert_eq!(before_text, after_text);
    // A "nothing to undo" status was pushed.
    let last = app.snapshot.last_message().unwrap();
    assert!(last.text.contains("undo"));
}

#[test]
fn undo_list_modal_toggles() {
    let mut app = App::new();
    assert!(app.undo_list.is_none());
    app.toggle_undo_list();
    assert!(app.undo_list.is_some());
    app.toggle_undo_list();
    assert!(app.undo_list.is_none());
}

#[test]
fn undo_list_modal_handles_navigation_keys() {
    let mut app = App::new();
    app.toggle_undo_list();
    assert!(app.undo_list.is_some());
    // Esc closes.
    app.handle_event(&key(KeyCode::Esc));
    assert!(app.undo_list.is_none());
}

#[test]
fn ctrl_underscore_invokes_undo_command() {
    let mut app = App::new();
    app.handle_event(&key_mod(KeyCode::Char('_'), KeyModifiers::CONTROL));
    let last = app.snapshot.last_message().unwrap();
    assert!(last.text.contains("undo"));
}
