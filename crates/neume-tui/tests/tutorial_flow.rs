//! Walk the tutorial overlay step-by-step, asserting navigation
//! semantics: Enter / Right advance, Backspace / Left retreat,
//! Esc dismisses.

#[path = "e2e_harness.rs"]
mod harness;

use crossterm::event::KeyCode;
use harness::{E2eApp, k};
use neume_tui::Focus;

fn fresh_with_tutorial() -> E2eApp {
    let mut h = E2eApp::new(120, 40);
    h.app_mut().tutorial_step = Some(0);
    h.app_mut().focus = Focus::Ast;
    h
}

#[test]
fn tutorial_starts_at_step_zero() {
    let h = fresh_with_tutorial();
    assert_eq!(h.app().tutorial_step, Some(0));
}

#[test]
fn enter_advances_to_next_step() {
    let mut h = fresh_with_tutorial();
    h.press(&k(KeyCode::Enter));
    assert_eq!(h.app_mut().tutorial_step, Some(1));
}

#[test]
fn right_arrow_advances_to_next_step() {
    let mut h = fresh_with_tutorial();
    h.press(&k(KeyCode::Right));
    assert_eq!(h.app_mut().tutorial_step, Some(1));
}

#[test]
fn backspace_retreats_one_step() {
    let mut h = fresh_with_tutorial();
    h.press(&k(KeyCode::Enter));
    h.press(&k(KeyCode::Enter));
    assert_eq!(h.app_mut().tutorial_step, Some(2));
    h.press(&k(KeyCode::Backspace));
    assert_eq!(h.app_mut().tutorial_step, Some(1));
}

#[test]
fn left_arrow_retreats_one_step() {
    let mut h = fresh_with_tutorial();
    h.press(&k(KeyCode::Enter));
    h.press(&k(KeyCode::Enter));
    h.press(&k(KeyCode::Left));
    assert_eq!(h.app_mut().tutorial_step, Some(1));
}

#[test]
fn esc_dismisses_tutorial() {
    let mut h = fresh_with_tutorial();
    h.press(&k(KeyCode::Esc));
    assert_eq!(h.app_mut().tutorial_step, None);
}

#[test]
fn tutorial_captures_arrow_keys_when_active() {
    // While the tutorial is active, Right / Left navigate it
    // rather than dispatching to underlying widgets. Verify the
    // log pane doesn't toggle (which it shouldn't anyway from
    // arrows, but the modal-interception path runs through here).
    let mut h = fresh_with_tutorial();
    let before_log = h.app_mut().show_log;
    h.press(&k(KeyCode::Right));
    h.press(&k(KeyCode::Right));
    assert_eq!(h.app_mut().show_log, before_log);
    assert_eq!(h.app_mut().tutorial_step, Some(2));
}

#[test]
fn tutorial_does_not_block_source_editing() {
    let mut h = E2eApp::new(120, 40);
    h.app_mut().tutorial_step = Some(0);
    h.app_mut().focus = Focus::Source;
    h.app_mut().source.insert_char('a');
    h.press(&k(KeyCode::Home));

    h.press(&k(KeyCode::Right));
    assert_eq!(h.app_mut().source.cursor(), (0, 1));
    assert_eq!(h.app_mut().tutorial_step, Some(0));

    h.press(&k(KeyCode::Enter));
    assert_eq!(h.app_mut().source.lines().len(), 2);
    assert_eq!(h.app_mut().tutorial_step, Some(0));
}
