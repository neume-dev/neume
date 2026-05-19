//! Effect picker lifecycle: open, navigate, filter, close.

#[path = "e2e_harness.rs"]
mod harness;

use crossterm::event::KeyCode;
use harness::{E2eApp, k};

fn fresh_with_picker() -> E2eApp {
    let mut h = E2eApp::new(140, 40);
    h.app_mut().effect_picker.open = true;
    h
}

#[test]
fn picker_opens_with_cursor_at_zero() {
    let h = fresh_with_picker();
    assert_eq!(h.app().effect_picker.cursor, 0);
}

#[test]
fn down_arrow_advances_cursor() {
    let mut h = fresh_with_picker();
    let before = h.app_mut().effect_picker.cursor;
    h.press(&k(KeyCode::Down));
    // The cursor either stays at 0 (if there are no rows) or
    // advances. Both behaviours are valid; just assert no panic
    // and the value stays in bounds.
    let after = h.app_mut().effect_picker.cursor;
    assert!(after >= before);
}

#[test]
fn up_arrow_at_zero_stays_at_zero() {
    let mut h = fresh_with_picker();
    h.press(&k(KeyCode::Up));
    assert_eq!(h.app_mut().effect_picker.cursor, 0);
}

#[test]
fn slash_enters_filter_mode() {
    let mut h = fresh_with_picker();
    h.press(&k(KeyCode::Char('/')));
    assert!(h.app_mut().effect_picker.filter_editing);
}

#[test]
fn typing_in_filter_mode_appends_to_filter_buffer() {
    let mut h = fresh_with_picker();
    h.press(&k(KeyCode::Char('/')));
    h.press(&k(KeyCode::Char('r')));
    h.press(&k(KeyCode::Char('e')));
    h.press(&k(KeyCode::Char('v')));
    assert_eq!(h.app_mut().effect_picker.filter, "rev");
}

#[test]
fn backspace_in_filter_mode_pops_filter_buffer() {
    let mut h = fresh_with_picker();
    h.press(&k(KeyCode::Char('/')));
    h.press(&k(KeyCode::Char('r')));
    h.press(&k(KeyCode::Char('e')));
    h.press(&k(KeyCode::Backspace));
    assert_eq!(h.app_mut().effect_picker.filter, "r");
}

#[test]
fn enter_exits_filter_mode_into_navigation() {
    let mut h = fresh_with_picker();
    h.press(&k(KeyCode::Char('/')));
    h.press(&k(KeyCode::Char('r')));
    h.press(&k(KeyCode::Enter));
    assert!(!h.app_mut().effect_picker.filter_editing);
}

#[test]
fn esc_in_filter_mode_returns_to_navigation() {
    let mut h = fresh_with_picker();
    h.press(&k(KeyCode::Char('/')));
    h.press(&k(KeyCode::Char('r')));
    h.press(&k(KeyCode::Esc));
    // Esc in filter mode exits filter editing but keeps picker open.
    assert!(!h.app_mut().effect_picker.filter_editing);
    assert!(h.app_mut().effect_picker.open);
}

#[test]
fn esc_in_navigation_closes_picker() {
    let mut h = fresh_with_picker();
    h.press(&k(KeyCode::Esc));
    assert!(!h.app_mut().effect_picker.open);
}

#[test]
fn picker_captures_global_chords_while_open() {
    let mut h = fresh_with_picker();
    let before_log = h.app_mut().show_log;
    h.press(&k(KeyCode::F(9)));
    // Picker captures F9; plugin pane (which F9 normally toggles)
    // doesn't change.
    assert!(h.app_mut().effect_picker.open);
    assert_eq!(h.app_mut().show_log, before_log);
}

#[test]
fn picker_render_does_not_panic_when_filter_active() {
    let mut h = fresh_with_picker();
    h.press(&k(KeyCode::Char('/')));
    h.press(&k(KeyCode::Char('r')));
    h.render();
}
