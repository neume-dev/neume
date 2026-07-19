//! Source-pane cursor movement through the tui-textarea editor.
//!
//! The actual keystroke -> cursor handling is performed by
//! `tui-textarea` (vendored upstream). These tests exercise the
//! integration: keys reach the textarea, cursor reports update,
//! buffer mutations stay in sync with `source.lines()`.

#[path = "e2e_harness.rs"]
mod harness;

use crossterm::event::KeyCode;
use harness::{E2eApp, k};

fn fresh() -> E2eApp {
    let mut h = E2eApp::new(140, 40);
    h.load_source("@bpm 120\nvoice v on drums = \"60 62\"\nsection 'A' bars 0..4\n");
    h
}

#[test]
fn cursor_starts_at_origin() {
    let mut h = fresh();
    assert_eq!(h.app_mut().source.cursor(), (0, 0));
}

#[test]
fn down_arrow_moves_cursor_to_next_line() {
    let mut h = fresh();
    // Move focus to source pane so the textarea receives input.
    while !matches!(h.app_mut().focus, neume_tui::Focus::Source) {
        h.press(&k(KeyCode::Tab));
    }
    h.press(&k(KeyCode::Down));
    let (row, _col) = h.app_mut().source.cursor();
    assert!(
        row >= 1,
        "cursor should advance at least one row; got {row}"
    );
}

#[test]
fn right_arrow_moves_cursor_forward_on_first_line() {
    let mut h = fresh();
    while !matches!(h.app_mut().focus, neume_tui::Focus::Source) {
        h.press(&k(KeyCode::Tab));
    }
    let (_, col_before) = h.app_mut().source.cursor();
    h.press(&k(KeyCode::Right));
    let (_, col_after) = h.app_mut().source.cursor();
    assert!(col_after > col_before);
}

#[test]
fn end_key_moves_cursor_to_eol() {
    let mut h = fresh();
    while !matches!(h.app_mut().focus, neume_tui::Focus::Source) {
        h.press(&k(KeyCode::Tab));
    }
    h.press(&k(KeyCode::End));
    let (_, col) = h.app_mut().source.cursor();
    // Line 0 is "@bpm 120" → 8 chars; col should be near that.
    assert!(col >= 5);
}

#[test]
fn home_key_moves_cursor_to_bol() {
    let mut h = fresh();
    while !matches!(h.app_mut().focus, neume_tui::Focus::Source) {
        h.press(&k(KeyCode::Tab));
    }
    h.press(&k(KeyCode::End));
    h.press(&k(KeyCode::Home));
    let (_, col) = h.app_mut().source.cursor();
    assert_eq!(col, 0);
}

#[test]
fn cursor_movement_does_not_modify_buffer() {
    let mut h = fresh();
    let before = h.app_mut().source.lines().to_vec();
    while !matches!(h.app_mut().focus, neume_tui::Focus::Source) {
        h.press(&k(KeyCode::Tab));
    }
    for _ in 0..3 {
        h.press(&k(KeyCode::Down));
    }
    for _ in 0..3 {
        h.press(&k(KeyCode::Right));
    }
    let after = h.app_mut().source.lines().to_vec();
    assert_eq!(before, after);
}

#[test]
fn source_has_three_lines_after_load() {
    let h = fresh();
    let lines = h.app().source.lines();
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0], "@bpm 120");
    assert_eq!(lines[1], "voice v on drums = \"60 62\"");
    assert_eq!(lines[2], "section 'A' bars 0..4");
}

#[test]
fn multi_line_source_renders_without_panic() {
    let mut h = fresh();
    h.render();
}
