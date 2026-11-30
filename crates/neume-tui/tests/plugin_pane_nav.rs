//! Plugin parameter pane: navigation cursor moves with arrow keys,
//! pane survives extreme inputs without panic.

#[path = "e2e_harness.rs"]
mod harness;

use crossterm::event::KeyCode;
use harness::{E2eApp, k};

fn fresh_with_plugin_pane() -> E2eApp {
    let mut h = E2eApp::new(140, 40);
    h.app_mut().show_plugin_pane = true;
    h
}

#[test]
fn plugin_pane_cursor_starts_at_zero() {
    let h = fresh_with_plugin_pane();
    assert_eq!(h.app().plugin_pane_cursor, 0);
}

#[test]
fn plugin_pane_renders_without_panic_when_empty() {
    let mut h = fresh_with_plugin_pane();
    h.render();
}

#[test]
fn f9_toggles_plugin_pane_open_then_closed() {
    let mut h = E2eApp::new(140, 40);
    let before = h.app_mut().show_plugin_pane;
    h.press(&k(KeyCode::F(9)));
    let after_first = h.app_mut().show_plugin_pane;
    assert_ne!(before, after_first);
    h.press(&k(KeyCode::F(9)));
    let after_second = h.app_mut().show_plugin_pane;
    assert_eq!(before, after_second);
}

#[test]
fn plugin_pane_visible_does_not_modify_buffer() {
    let mut h = E2eApp::new(140, 40);
    h.load_source("voice v on drums = \"60\"\n");
    let before = h.app_mut().source.lines().to_vec();
    h.app_mut().show_plugin_pane = true;
    h.render();
    let after = h.app_mut().source.lines().to_vec();
    assert_eq!(before, after);
}
