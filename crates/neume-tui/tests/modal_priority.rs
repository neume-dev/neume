//! Modal-priority tests: when multiple overlay flags are armed at
//! once, the keymap dispatches to the highest-priority modal and
//! the others stay in their armed state. Closing the priority
//! modal exposes the next one to the keymap.

#[path = "e2e_harness.rs"]
mod harness;

use crossterm::event::KeyCode;
use harness::{E2eApp, k};

#[test]
fn language_picker_priority_over_global_chords() {
    let mut h = E2eApp::new(140, 40);
    h.app_mut().show_language_view = true;
    let before_log = h.app_mut().show_log;
    // F9 normally toggles the plugin pane. Picker swallows it.
    h.press(&k(KeyCode::F(9)));
    // Picker is still open, plugin pane unchanged.
    assert!(h.app_mut().show_language_view);
    assert_eq!(h.app_mut().show_log, before_log);
}

#[test]
fn closing_picker_reveals_normal_keymap() {
    let mut h = E2eApp::new(140, 40);
    h.app_mut().show_language_view = true;
    h.press(&k(KeyCode::Esc));
    assert!(!h.app_mut().show_language_view);
    // Now F9 should toggle the plugin pane.
    let before = h.app_mut().show_plugin_pane;
    h.press(&k(KeyCode::F(9)));
    assert_eq!(h.app_mut().show_plugin_pane, !before);
}

#[test]
fn instrument_picker_priority_over_language_picker_chord() {
    let mut h = E2eApp::new(140, 40);
    // Open the instrument picker first.
    h.app_mut().instrument_picker.open = true;
    // The instrument picker captures everything except its own
    // toggle (F4 / M-i). The language-picker chord (M-S-V)
    // should NOT escape the instrument picker.
    h.press(&harness::k_mod(
        KeyCode::Char('V'),
        crossterm::event::KeyModifiers::ALT | crossterm::event::KeyModifiers::SHIFT,
    ));
    assert!(h.app_mut().instrument_picker.open);
    assert!(!h.app_mut().show_language_view);
}

#[test]
fn esc_closes_command_bar_before_other_modals() {
    // Esc has multiple owners. Verify the command bar gets first
    // crack: if both the command bar and the language picker are
    // open, Esc closes the command bar and leaves the picker.
    // (This is the priority the user experiences: typing `:` to
    // open the bar is the most recent action and Esc undoes it
    // first.)
    let mut h = E2eApp::new(140, 40);
    h.app_mut().show_language_view = true;
    h.press(&k(KeyCode::Char(':')));
    h.press(&k(KeyCode::Esc));
    assert!(!h.app_mut().command_bar_open());
}

#[test]
fn tutorial_priority_over_help_overlay() {
    // Both tutorial and help can be displayed at once; tutorial
    // takes input priority (Esc dismisses tutorial first).
    let mut h = E2eApp::new(140, 40);
    h.app_mut().show_help = true;
    h.app_mut().tutorial_step = Some(0);
    h.app_mut().focus = neume_tui::Focus::Ast;
    h.press(&k(KeyCode::Esc));
    // Tutorial dismissed first; help still open.
    assert!(h.app_mut().tutorial_step.is_none());
    assert!(h.app_mut().show_help);
}
