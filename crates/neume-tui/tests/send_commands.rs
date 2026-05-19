//! `:send` and `:send-*` routing commands — error-path coverage
//! (the happy paths require a loaded session with active tracks).

#[path = "e2e_harness.rs"]
mod harness;

use harness::E2eApp;

fn fresh() -> E2eApp {
    E2eApp::new(140, 40)
}

#[test]
fn send_without_args_surfaces_error() {
    let mut h = fresh();
    let before = h.app_mut().snapshot.messages.len();
    h.run_command("send");
    assert!(h.app_mut().snapshot.messages.len() > before);
}

#[test]
fn send_with_partial_args_surfaces_error() {
    let mut h = fresh();
    let before = h.app_mut().snapshot.messages.len();
    h.run_command("send kick 0");
    assert!(h.app_mut().snapshot.messages.len() > before);
}

#[test]
fn send_add_without_args_surfaces_error() {
    let mut h = fresh();
    let before = h.app_mut().snapshot.messages.len();
    h.run_command("send-add");
    assert!(h.app_mut().snapshot.messages.len() > before);
}

#[test]
fn send_add_with_partial_args_surfaces_error() {
    let mut h = fresh();
    let before = h.app_mut().snapshot.messages.len();
    h.run_command("send-add kick reverb");
    assert!(h.app_mut().snapshot.messages.len() > before);
}

#[test]
fn send_remove_without_args_surfaces_error() {
    let mut h = fresh();
    let before = h.app_mut().snapshot.messages.len();
    h.run_command("send-remove");
    assert!(h.app_mut().snapshot.messages.len() > before);
}

#[test]
fn send_mode_without_args_surfaces_error() {
    let mut h = fresh();
    let before = h.app_mut().snapshot.messages.len();
    h.run_command("send-mode");
    assert!(h.app_mut().snapshot.messages.len() > before);
}

#[test]
fn send_mode_with_invalid_mode_surfaces_error() {
    let mut h = fresh();
    let before = h.app_mut().snapshot.messages.len();
    h.run_command("send-mode kick 0 garbled");
    assert!(h.app_mut().snapshot.messages.len() > before);
}

#[test]
fn send_enable_without_args_surfaces_error() {
    let mut h = fresh();
    let before = h.app_mut().snapshot.messages.len();
    h.run_command("send-enable");
    assert!(h.app_mut().snapshot.messages.len() > before);
}

#[test]
fn send_enable_invalid_arg_surfaces_error() {
    let mut h = fresh();
    let before = h.app_mut().snapshot.messages.len();
    h.run_command("send-enable kick 0 maybe");
    assert!(h.app_mut().snapshot.messages.len() > before);
}

#[test]
fn stop_track_without_arg_surfaces_error() {
    let mut h = fresh();
    let before = h.app_mut().snapshot.messages.len();
    h.run_command("stop-track");
    assert!(h.app_mut().snapshot.messages.len() > before);
}
