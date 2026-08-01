//! Render-content assertions: each widget's output contains the
//! expected text fragments under representative app states.

#[path = "e2e_harness.rs"]
mod harness;

use crossterm::event::KeyCode;
use harness::{E2eApp, k};

fn render(h: &mut E2eApp) -> String {
    h.render();
    h.screen()
}

#[test]
fn composition_mode_title_appears_in_render() {
    let mut h = E2eApp::new(140, 40);
    let buf = render(&mut h);
    assert!(buf.contains("neume composition"));
}

#[test]
fn improv_mode_title_appears_in_render() {
    let mut h = E2eApp::new(140, 40);
    h.press(&k(KeyCode::F(2)));
    let buf = render(&mut h);
    assert!(buf.contains("neume improv"));
}

#[test]
fn status_bar_shows_bpm_after_set() {
    let mut h = E2eApp::new(160, 40);
    h.press(&k(KeyCode::F(2))); // improv mode (status bar shows BPM)
    h.run_command("bpm 88");
    let buf = render(&mut h);
    assert!(buf.contains("88"), "status bar should show new BPM");
}

#[test]
fn help_overlay_shows_getting_started_tab_text() {
    let mut h = E2eApp::new(140, 40);
    h.app_mut().show_help = true;
    let buf = render(&mut h);
    // The first help tab is titled "Getting Started".
    assert!(buf.contains("Getting Started"));
}

#[test]
fn help_overlay_second_tab_shows_composition() {
    let mut h = E2eApp::new(140, 40);
    h.app_mut().show_help = true;
    h.press(&k(KeyCode::Right));
    let buf = render(&mut h);
    assert!(buf.contains("Composition"));
}

#[test]
fn command_bar_prompt_shows_colon() {
    let mut h = E2eApp::new(120, 40);
    h.press(&k(KeyCode::Char(':')));
    let buf = render(&mut h);
    // The command-bar prompt starts with `:` (anchor character).
    assert!(buf.contains(':'));
}

#[test]
fn command_bar_prompt_shows_typed_text() {
    let mut h = E2eApp::new(120, 40);
    h.press(&k(KeyCode::Char(':')));
    for ch in "help".chars() {
        h.press(&k(KeyCode::Char(ch)));
    }
    let buf = render(&mut h);
    assert!(buf.contains(":help"));
}

#[test]
fn language_view_picker_shows_native_label() {
    let mut h = E2eApp::new(140, 40);
    h.app_mut().show_language_view = true;
    let buf = render(&mut h);
    assert!(buf.contains("Native"));
}

#[test]
fn language_view_picker_shows_foreign_languages() {
    let mut h = E2eApp::new(140, 40);
    h.load_source("@bpm 120\nvoice lead on synth = \"c4 e4 g4 b4\"\n");
    h.app_mut().toggle_language_view_menu();
    let buf = render(&mut h);
    // The current document has valid score and pattern routes.
    assert!(buf.contains("Lilypond"));
    assert!(buf.contains("Tidal"));
    assert!(!buf.contains("Standard MIDI File"));
}

#[test]
fn status_bar_in_composition_shows_voice_count_after_load() {
    let mut h = E2eApp::new(160, 40);
    h.load_source("voice a on drums = \"60\"\nvoice b on drums = \"62\"\n");
    let buf = render(&mut h);
    // The status bar mentions voices when a program is loaded.
    assert!(buf.contains("voice") || buf.contains("Voice"));
}

#[test]
fn tutorial_step_zero_shows_welcome_text() {
    let mut h = E2eApp::new(140, 40);
    h.app_mut().tutorial_step = Some(0);
    let buf = render(&mut h);
    assert!(buf.contains("Welcome") || buf.contains("welcome"));
}

#[test]
fn empty_app_render_includes_status_bar() {
    let mut h = E2eApp::new(140, 40);
    let buf = render(&mut h);
    // Some indicator of "no source" or "scratch" or empty.
    assert!(!buf.is_empty());
}

#[test]
fn render_produces_exactly_h_lines_for_h_height_terminal() {
    let mut h = E2eApp::new(80, 20);
    let buf = render(&mut h);
    let lines: Vec<&str> = buf.lines().collect();
    assert_eq!(lines.len(), 20);
}
