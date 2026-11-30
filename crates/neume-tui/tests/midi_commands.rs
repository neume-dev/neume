//! `:midi` command surface.

#[path = "e2e_harness.rs"]
mod harness;

use harness::E2eApp;

fn fresh() -> E2eApp {
    E2eApp::new(140, 40)
}

#[test]
fn midi_without_subcommand_surfaces_usage_error() {
    let mut h = fresh();
    let before = h.app_mut().snapshot.messages.len();
    h.run_command("midi");
    assert!(h.app_mut().snapshot.messages.len() > before);
}

#[test]
fn midi_list_inputs_does_not_panic() {
    let mut h = fresh();
    // May post real ports or just say "no MIDI hardware"; either
    // way: no panic.
    h.run_command("midi list-inputs");
}

#[test]
fn midi_list_outputs_does_not_panic() {
    let mut h = fresh();
    h.run_command("midi list-outputs");
}

#[test]
fn midi_unknown_subcommand_surfaces_error() {
    let mut h = fresh();
    let before = h.app_mut().snapshot.messages.len();
    h.run_command("midi elaborate");
    assert!(h.app_mut().snapshot.messages.len() > before);
}
