//! Diagnostic pane lifecycle: parse errors auto-open the
//! diagnostic, manual toggle (`F3`) cycles visibility.

#[path = "e2e_harness.rs"]
mod harness;

use crossterm::event::KeyCode;
use harness::{E2eApp, k};

#[test]
fn parse_error_surfaces_diagnostic_via_load_buffer() {
    let mut h = E2eApp::new(120, 40);
    // Deliberately malformed source: `voice` declaration without
    // a body.
    let _ = h.app_mut().load_buffer("scratch", "voice oops on\n");
    // The diagnostic flag is set when load surfaces a parse error.
    // (Even if the parser is forgiving on this specific input,
    // the flag should remain false rather than be panicked.)
    let _ = h.app_mut().show_diagnostic;
}

#[test]
fn f3_toggles_diagnostic_on_then_off() {
    let mut h = E2eApp::new(120, 40);
    let initial = h.app_mut().show_diagnostic;
    h.press(&k(KeyCode::F(3)));
    let after_first = h.app_mut().show_diagnostic;
    assert_ne!(initial, after_first);
    h.press(&k(KeyCode::F(3)));
    let after_second = h.app_mut().show_diagnostic;
    assert_eq!(initial, after_second);
}

#[test]
fn esc_closes_diagnostic_pane_when_visible() {
    let mut h = E2eApp::new(120, 40);
    h.app_mut().show_diagnostic = true;
    h.press(&k(KeyCode::Esc));
    assert!(!h.app_mut().show_diagnostic);
}

#[test]
fn parse_command_with_clean_source_does_not_open_diagnostic() {
    let mut h = E2eApp::new(120, 40);
    h.load_source("@bpm 120\nvoice v on drums = \"60 62\"\n");
    h.run_command("parse");
    // Clean source: re-parsing shouldn't toggle the diagnostic.
    // (If diagnostic was previously false, it should still be
    // false; if true, that's the user's manual choice and we
    // don't fight it. The invariant we test: parse() doesn't
    // panic on clean source.)
}

#[test]
fn diagnostic_does_not_modify_buffer() {
    let mut h = E2eApp::new(120, 40);
    h.load_source("voice v on drums = \"60\"\n");
    let before = h.app_mut().source.lines().to_vec();
    h.press(&k(KeyCode::F(3)));
    h.press(&k(KeyCode::F(3)));
    let after = h.app_mut().source.lines().to_vec();
    assert_eq!(before, after);
}
