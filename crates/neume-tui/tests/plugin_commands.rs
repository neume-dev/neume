//! `:plugin-*` and `:gui` commands.

#[path = "e2e_harness.rs"]
mod harness;

use harness::E2eApp;

fn fresh() -> E2eApp {
    E2eApp::new(140, 40)
}

#[test]
fn plugin_list_without_session_does_not_panic() {
    let mut h = fresh();
    h.run_command("plugin-list");
}

#[test]
fn plugin_param_without_args_surfaces_error() {
    let mut h = fresh();
    let before = h.app_mut().snapshot.messages.len();
    h.run_command("plugin-param");
    assert!(h.app_mut().snapshot.messages.len() > before);
}

#[test]
fn plugin_param_with_partial_args_surfaces_error() {
    let mut h = fresh();
    let before = h.app_mut().snapshot.messages.len();
    h.run_command("plugin-param kick");
    assert!(h.app_mut().snapshot.messages.len() > before);
}

#[test]
fn plugin_map_without_args_surfaces_error() {
    let mut h = fresh();
    let before = h.app_mut().snapshot.messages.len();
    h.run_command("plugin-map");
    assert!(h.app_mut().snapshot.messages.len() > before);
}

#[test]
fn plugin_unmap_without_args_surfaces_error() {
    let mut h = fresh();
    let before = h.app_mut().snapshot.messages.len();
    h.run_command("plugin-unmap");
    assert!(h.app_mut().snapshot.messages.len() > before);
}

#[test]
fn plugin_midi_map_without_session_does_not_panic() {
    let mut h = fresh();
    h.run_command("plugin-midi-map");
}

#[test]
fn gui_command_without_args_does_not_panic() {
    let mut h = fresh();
    h.run_command("gui");
}
