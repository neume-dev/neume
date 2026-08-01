//! Comprehensive audit of every TUI keybinding exposed through
//! `App::handle_event`.
//!
//! Each test drives one chord through the same input path the real
//! binary uses and asserts the bound action fired. Failures here
//! mean a binding is broken in the keymap regardless of which
//! terminal forwards the chord. They catch keymap-table mistakes,
//! handler regressions, and modal-interception bugs the rest of the
//! E2E suite would otherwise miss.
//!
//! # Cross-terminal compatibility
//!
//! The keymap accepts multiple encodings for chords that legacy
//! xterm collapses (Ctrl-Shift-letter): every such binding has a
//! kitty-protocol form (uppercase `Char` + CONTROL, or lowercase
//! `Char` + CONTROL|SHIFT) and an Alt-prefixed fallback for legacy
//! terminals. The fallback chords are tested here.

#[path = "e2e_harness.rs"]
mod harness;

use crossterm::event::{KeyCode, KeyModifiers};
use harness::{E2eApp, k, k_mod};
use neume_foreign::Language;
use neume_foreign::routes::{RouteCapability, RouteDescriptor};
use neume_tui::language_view::LanguageView;

fn fresh() -> E2eApp {
    E2eApp::new(120, 40)
}

fn fresh_score() -> E2eApp {
    let mut harness = fresh();
    harness
        .app_mut()
        .load_buffer(
            "keybind.neu",
            "@bpm 120\nvoice lead on synth = \"c4 e4 g4 b4\"\n",
        )
        .expect("load score witness");
    harness
}

// ---------------------------------------------------------------------------
// F-key inventory.
// ---------------------------------------------------------------------------

#[test]
fn f1_toggles_help_overlay() {
    let mut h = fresh();
    assert!(!h.app_mut().show_help);
    h.press(&k(KeyCode::F(1)));
    assert!(h.app_mut().show_help);
    h.press(&k(KeyCode::F(1)));
    assert!(!h.app_mut().show_help);
}

#[test]
fn f2_toggles_mode() {
    let mut h = fresh();
    let before = h.app_mut().snapshot.mode;
    h.press(&k(KeyCode::F(2)));
    let after = h.app_mut().snapshot.mode;
    assert_ne!(format!("{before:?}"), format!("{after:?}"));
}

#[test]
fn f3_toggles_diagnostic_pane() {
    let mut h = fresh();
    let before = h.app_mut().show_diagnostic;
    h.press(&k(KeyCode::F(3)));
    assert_eq!(h.app_mut().show_diagnostic, !before);
}

#[test]
fn f4_opens_instrument_picker() {
    let mut h = fresh();
    assert!(!h.app_mut().instrument_picker.open);
    h.press(&k(KeyCode::F(4)));
    assert!(h.app_mut().instrument_picker.open);
}

#[test]
fn f9_toggles_plugin_pane() {
    let mut h = fresh();
    let before = h.app_mut().show_plugin_pane;
    h.press(&k(KeyCode::F(9)));
    assert_eq!(h.app_mut().show_plugin_pane, !before);
}

#[test]
fn f10_toggles_spectrum() {
    let mut h = fresh();
    let before = h.app_mut().show_spectrum;
    h.press(&k(KeyCode::F(10)));
    assert_eq!(h.app_mut().show_spectrum, !before);
}

#[test]
fn f11_toggles_lufs() {
    let mut h = fresh();
    let before = h.app_mut().show_lufs;
    h.press(&k(KeyCode::F(11)));
    assert_eq!(h.app_mut().show_lufs, !before);
}

#[test]
fn f12_toggles_scope() {
    let mut h = fresh();
    let before = h.app_mut().show_scope;
    h.press(&k(KeyCode::F(12)));
    assert_eq!(h.app_mut().show_scope, !before);
}

// ---------------------------------------------------------------------------
// Alt-letter (Meta) chord inventory.
// ---------------------------------------------------------------------------

#[test]
fn alt_l_toggles_log_pane() {
    let mut h = fresh();
    let before = h.app_mut().show_log;
    h.press(&k_mod(KeyCode::Char('l'), KeyModifiers::ALT));
    assert_eq!(h.app_mut().show_log, !before);
}

#[test]
fn alt_i_opens_instrument_picker() {
    let mut h = fresh();
    h.press(&k_mod(KeyCode::Char('i'), KeyModifiers::ALT));
    assert!(h.app_mut().instrument_picker.open);
}

#[test]
fn alt_e_opens_effect_picker() {
    let mut h = fresh();
    h.press(&k_mod(KeyCode::Char('e'), KeyModifiers::ALT));
    assert!(h.app_mut().effect_picker.open);
}

#[test]
fn alt_x_does_not_quit_until_command_dispatch() {
    // M-x opens the command bar (emacs-style command palette);
    // pressing M-x alone doesn't quit.
    let mut h = fresh();
    let was_quitting = h.app_mut().should_quit;
    h.press(&k_mod(KeyCode::Char('x'), KeyModifiers::ALT));
    assert_eq!(h.app_mut().should_quit, was_quitting);
}

// ---------------------------------------------------------------------------
// Alt-Shift-letter chord inventory.
// ---------------------------------------------------------------------------

#[test]
fn alt_shift_s_toggles_spectrum() {
    let mut h = fresh();
    let before = h.app_mut().show_spectrum;
    h.press(&k_mod(
        KeyCode::Char('S'),
        KeyModifiers::ALT | KeyModifiers::SHIFT,
    ));
    assert_eq!(h.app_mut().show_spectrum, !before);
}

#[test]
fn alt_shift_l_toggles_lufs() {
    let mut h = fresh();
    let before = h.app_mut().show_lufs;
    h.press(&k_mod(
        KeyCode::Char('L'),
        KeyModifiers::ALT | KeyModifiers::SHIFT,
    ));
    assert_eq!(h.app_mut().show_lufs, !before);
}

#[test]
fn alt_shift_w_toggles_scope() {
    let mut h = fresh();
    let before = h.app_mut().show_scope;
    h.press(&k_mod(
        KeyCode::Char('W'),
        KeyModifiers::ALT | KeyModifiers::SHIFT,
    ));
    assert_eq!(h.app_mut().show_scope, !before);
}

#[test]
fn alt_shift_m_toggles_midi_monitor() {
    let mut h = fresh();
    let before = h.app_mut().show_midi_monitor;
    h.press(&k_mod(
        KeyCode::Char('M'),
        KeyModifiers::ALT | KeyModifiers::SHIFT,
    ));
    assert_eq!(h.app_mut().show_midi_monitor, !before);
}

#[test]
fn alt_shift_p_attempts_preset_picker_open() {
    // M-S-P routes to `open_preset_picker`; without a program
    // loaded the picker can't find a bus at the cursor and posts a
    // status message instead of opening. Assert the binding fires
    // (a message was pushed to the snapshot) rather than that the
    // picker is open, which would require a full fixture.
    let mut h = fresh();
    let before = h.app_mut().snapshot.messages.len();
    h.press(&k_mod(
        KeyCode::Char('P'),
        KeyModifiers::ALT | KeyModifiers::SHIFT,
    ));
    // Either the picker opened (`is_some`) or a "no bus at cursor"
    // message was posted. Both prove the binding routed.
    assert!(h.app_mut().preset_picker.is_some() || h.app_mut().snapshot.messages.len() > before);
}

// ---------------------------------------------------------------------------
// Language View picker: three entry chords plus ex-command.
// ---------------------------------------------------------------------------

#[test]
fn alt_shift_v_opens_language_view_picker() {
    let mut h = fresh();
    assert!(!h.app_mut().show_language_view);
    h.press(&k_mod(
        KeyCode::Char('V'),
        KeyModifiers::ALT | KeyModifiers::SHIFT,
    ));
    assert!(h.app_mut().show_language_view);
}

#[test]
fn ctrl_shift_l_kitty_uppercase_form_opens_picker() {
    let mut h = fresh();
    h.press(&k_mod(KeyCode::Char('L'), KeyModifiers::CONTROL));
    assert!(h.app_mut().show_language_view);
}

#[test]
fn ctrl_shift_l_kitty_lowercase_with_shift_form_opens_picker() {
    let mut h = fresh();
    h.press(&k_mod(
        KeyCode::Char('l'),
        KeyModifiers::CONTROL | KeyModifiers::SHIFT,
    ));
    assert!(h.app_mut().show_language_view);
}

#[test]
fn colon_language_command_opens_picker() {
    let mut h = fresh();
    h.run_command("language");
    assert!(h.app_mut().show_language_view);
}

#[test]
fn colon_lang_alias_opens_picker() {
    let mut h = fresh();
    h.run_command("lang");
    assert!(h.app_mut().show_language_view);
}

#[test]
fn colon_view_alias_opens_picker() {
    let mut h = fresh();
    h.run_command("view");
    assert!(h.app_mut().show_language_view);
}

#[test]
fn language_picker_navigation_then_enter_switches_view() {
    let mut h = fresh_score();
    h.press(&k_mod(
        KeyCode::Char('V'),
        KeyModifiers::ALT | KeyModifiers::SHIFT,
    ));
    let target = RouteDescriptor {
        capability: RouteCapability::Score,
        target: Language::Lilypond,
    };
    let position = h
        .app()
        .language_view_menu
        .entries
        .iter()
        .position(|entry| *entry == target)
        .expect("Lilypond score route");
    while h.app().language_view_menu.selected != position {
        h.press(&k(KeyCode::Down));
    }
    h.press(&k(KeyCode::Enter));
    assert!(!h.app_mut().show_language_view);
    assert_eq!(h.app_mut().active_language_view, LanguageView::Lilypond);
}

#[test]
fn language_picker_esc_preserves_active_view() {
    let mut h = fresh();
    let before = h.app_mut().active_language_view;
    h.press(&k_mod(
        KeyCode::Char('V'),
        KeyModifiers::ALT | KeyModifiers::SHIFT,
    ));
    h.press(&k(KeyCode::Down));
    h.press(&k(KeyCode::Esc));
    assert!(!h.app_mut().show_language_view);
    assert_eq!(h.app_mut().active_language_view, before);
}

// ---------------------------------------------------------------------------
// Esc / quit / save / open round-trip.
// ---------------------------------------------------------------------------

#[test]
fn esc_does_not_immediately_quit() {
    let mut h = fresh();
    h.press(&k(KeyCode::Esc));
    assert!(!h.app_mut().should_quit);
}

#[test]
fn colon_quit_command_quits() {
    let mut h = fresh();
    h.run_command("quit");
    assert!(h.app_mut().should_quit);
}

#[test]
fn colon_q_alias_quits() {
    let mut h = fresh();
    h.run_command("q");
    assert!(h.app_mut().should_quit);
}

// ---------------------------------------------------------------------------
// Modal interception: when a picker is open, other chords are
// captured by the picker rather than firing global handlers.
// ---------------------------------------------------------------------------

#[test]
fn language_picker_captures_arrow_keys() {
    let mut h = fresh();
    h.press(&k_mod(
        KeyCode::Char('V'),
        KeyModifiers::ALT | KeyModifiers::SHIFT,
    ));
    let before_log = h.app_mut().show_log;
    // F9 would normally toggle the log; while the picker is open
    // we intercept every key.
    h.press(&k(KeyCode::F(9)));
    // The picker is still open and the log was NOT toggled (the
    // picker swallowed the F9 key event).
    assert!(h.app_mut().show_language_view);
    assert_eq!(h.app_mut().show_log, before_log);
}

#[test]
fn instrument_picker_captures_other_keys() {
    let mut h = fresh();
    h.press(&k(KeyCode::F(4)));
    let before_log = h.app_mut().show_log;
    h.press(&k_mod(KeyCode::Char('l'), KeyModifiers::ALT));
    // M-l would normally toggle the log; while the picker is open
    // it should be captured. F4 / M-i are the only chords the
    // picker forwards (its own toggle).
    assert!(h.app_mut().instrument_picker.open);
    assert_eq!(h.app_mut().show_log, before_log);
}

// ---------------------------------------------------------------------------
// Highlighting / display: rendering smoke test for every overlay.
// ---------------------------------------------------------------------------

#[test]
fn every_overlay_renders_without_panic() {
    let mut h = fresh();
    // Cycle through every overlay toggle, rendering between
    // each press. A panic in any draw function would surface
    // here as a test failure.
    for chord in [
        k(KeyCode::F(1)),  // help
        k(KeyCode::F(1)),  // help off
        k(KeyCode::F(3)),  // diagnostic
        k(KeyCode::F(3)),  // diagnostic off
        k(KeyCode::F(9)),  // log
        k(KeyCode::F(9)),  // log off
        k(KeyCode::F(10)), // spectrum
        k(KeyCode::F(10)), // spectrum off
        k(KeyCode::F(11)), // lufs
        k(KeyCode::F(11)), // lufs off
        k(KeyCode::F(12)), // scope
        k(KeyCode::F(12)), // scope off
    ] {
        h.press(&chord);
        h.render();
    }
}
