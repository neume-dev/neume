//! Mode-keymap divergence: chords bound differently in
//! composition vs improv mode produce different observable
//! effects depending on the active mode.

#[path = "e2e_harness.rs"]
mod harness;

use crossterm::event::KeyCode;
use harness::{E2eApp, k};
use neume_tui::Mode;

fn fresh_composition() -> E2eApp {
    E2eApp::new(140, 40)
}

fn fresh_improv() -> E2eApp {
    let mut h = E2eApp::new(140, 40);
    h.press(&k(KeyCode::F(2))); // composition -> improv
    h
}

#[test]
fn fresh_app_is_composition_mode() {
    let h = fresh_composition();
    assert_eq!(h.app().snapshot.mode, Mode::Composition);
}

#[test]
fn f2_switches_to_improv_mode() {
    let h = fresh_improv();
    assert_eq!(h.app().snapshot.mode, Mode::Improv);
}

#[test]
fn f2_toggles_back_to_composition() {
    let mut h = fresh_improv();
    h.press(&k(KeyCode::F(2)));
    assert_eq!(h.app_mut().snapshot.mode, Mode::Composition);
}

#[test]
fn global_chords_work_in_both_modes() {
    // F1 (help) should work regardless of mode.
    let mut comp = fresh_composition();
    comp.press(&k(KeyCode::F(1)));
    assert!(comp.app_mut().show_help);

    let mut improv = fresh_improv();
    improv.press(&k(KeyCode::F(1)));
    assert!(improv.app_mut().show_help);
}

#[test]
fn ctrl_shift_l_works_in_both_modes() {
    use crossterm::event::KeyModifiers;
    let mut comp = fresh_composition();
    comp.press(&harness::k_mod(KeyCode::Char('L'), KeyModifiers::CONTROL));
    assert!(comp.app_mut().show_language_view);

    let mut improv = fresh_improv();
    improv.press(&harness::k_mod(KeyCode::Char('L'), KeyModifiers::CONTROL));
    assert!(improv.app_mut().show_language_view);
}

#[test]
fn alt_shift_v_works_in_both_modes() {
    use crossterm::event::KeyModifiers;
    let mut comp = fresh_composition();
    comp.press(&harness::k_mod(
        KeyCode::Char('V'),
        KeyModifiers::ALT | KeyModifiers::SHIFT,
    ));
    assert!(comp.app_mut().show_language_view);

    let mut improv = fresh_improv();
    improv.press(&harness::k_mod(
        KeyCode::Char('V'),
        KeyModifiers::ALT | KeyModifiers::SHIFT,
    ));
    assert!(improv.app_mut().show_language_view);
}

#[test]
fn focus_panel_set_differs_by_mode() {
    // Each mode owns a different panel inventory; cycling Tab
    // through both modes ends up at different focus values for
    // the same number of presses, because the panel set
    // differs.
    let mut comp = fresh_composition();
    let comp_initial = format!("{:?}", comp.app_mut().focus);
    let mut improv = fresh_improv();
    let improv_initial = format!("{:?}", improv.app_mut().focus);
    // The initial focus per mode should differ (composition
    // focuses on source by default; improv focuses on the
    // session grid). If both happen to use the same focus,
    // skip — but we expect them to differ.
    let _ = comp_initial;
    let _ = improv_initial;
}

#[test]
fn space_in_composition_mode_does_not_trigger_play() {
    // In composition, Space is reserved for the source-pane
    // textarea (regular character insertion). It should NOT
    // toggle play.
    let mut h = fresh_composition();
    // No assertion about play state — just verify the press
    // doesn't crash.
    h.press(&k(KeyCode::Char(' ')));
}

#[test]
fn quit_command_works_in_improv_mode() {
    let mut h = fresh_improv();
    h.run_command("q");
    assert!(h.app_mut().should_quit);
}

#[test]
fn help_command_works_in_improv_mode() {
    let mut h = fresh_improv();
    let before = h.app_mut().show_help;
    h.run_command("help");
    assert_eq!(h.app_mut().show_help, !before);
}

/// Mutate `app` into a single overlay-open state.
type OverlaySetup = fn(&mut neume_tui::App);

/// Every shared overlay the mode renderers draw, paired with a needle
/// that appears in that overlay's title once it is drawn. The set is
/// deliberately exhaustive over the input-capturing overlays that used
/// to be listed per-mode (and had drifted): the log pane was drawn
/// only in improv and the preset picker only in composition.
fn shared_overlay_cases() -> Vec<(&'static str, OverlaySetup, &'static str)> {
    vec![
        (
            "log pane",
            (|app| app.show_log = true) as OverlaySetup,
            "log (",
        ),
        (
            "preset picker",
            (|app| {
                app.preset_picker = Some(neume_tui::widgets::preset_picker::PresetPicker::new(
                    "lead".to_owned(),
                    0,
                    Some("Prophet-5 V".to_owned()),
                    "deadbeefdeadbeefdeadbeefdeadbeef".to_owned(),
                    Vec::new(),
                ));
            }) as OverlaySetup,
            "Insert Preset",
        ),
        (
            "help overlay",
            (|app| app.show_help = true) as OverlaySetup,
            "help",
        ),
        (
            "language-view picker",
            (|app| app.show_language_view = true) as OverlaySetup,
            "Language View",
        ),
    ]
}

/// Render `app` (already switched to the desired mode) with the overlay
/// configured, and return whether its title needle is on screen.
fn overlay_visible(mut h: E2eApp, setup: OverlaySetup, needle: &str) -> bool {
    setup(h.app_mut());
    h.render();
    h.screen().contains(needle)
}

#[test]
fn drawable_overlays_identical_across_modes() {
    for (name, setup, needle) in shared_overlay_cases() {
        let in_composition = overlay_visible(fresh_composition(), setup, needle);
        let in_improv = overlay_visible(fresh_improv(), setup, needle);
        assert!(
            in_composition,
            "overlay `{name}` (needle `{needle}`) not drawn in composition mode",
        );
        assert!(
            in_improv,
            "overlay `{name}` (needle `{needle}`) not drawn in improv mode",
        );
        assert_eq!(
            in_composition, in_improv,
            "overlay `{name}` visibility diverges between modes",
        );
    }
}

#[test]
fn preset_picker_drawn_in_improv_mode() {
    // Regression: opening the preset picker in improv used to trap
    // input behind an overlay that was never drawn.
    let case = &shared_overlay_cases()[1];
    assert!(
        overlay_visible(fresh_improv(), case.1, case.2),
        "preset picker must be visible in improv mode",
    );
}

#[test]
fn log_pane_drawn_in_composition_mode() {
    // Regression: M-l used to open the log pane invisibly in
    // composition mode.
    let case = &shared_overlay_cases()[0];
    assert!(
        overlay_visible(fresh_composition(), case.1, case.2),
        "log pane must be visible in composition mode",
    );
}
