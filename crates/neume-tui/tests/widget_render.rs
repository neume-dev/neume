//! Integration smoke tests for the full app draw path.
//!
//! These exercise the per-mode renderers (which compose every widget
//! in this crate) against a TestBackend, so we catch regressions in
//! the integration glue between widgets, modes, and the App snapshot.

use ratatui::Terminal;
use ratatui::backend::TestBackend;

use neume_tui::App;
use neume_tui::Mode;

fn render(app: &mut App, w: u16, h: u16) -> String {
    let backend = TestBackend::new(w, h);
    let mut terminal = Terminal::new(backend).unwrap();
    app.render(&mut terminal).unwrap();
    let buffer = terminal.backend().buffer().clone();
    let mut out = String::new();
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            let cell = buffer.cell((x, y)).unwrap();
            out.push_str(cell.symbol());
        }
        out.push('\n');
    }
    out
}

#[test]
fn empty_app_composition_mode_renders() {
    let mut app = App::new();
    let buf = render(&mut app, 120, 40);
    assert!(buf.contains("neume composition"));
    assert!(buf.contains("stmts"));
}

#[test]
fn improv_mode_renders_after_load() {
    let mut app = App::new();
    app.load_buffer("scratch", "voice v on drums = \"60 62 64 65\"\n")
        .unwrap();
    app.toggle_mode();
    assert_eq!(app.snapshot.mode, Mode::Improv);
    let buf = render(&mut app, 130, 40);
    assert!(buf.contains("neume improv"));
    assert!(buf.contains("BPM"));
}

#[test]
fn help_overlay_renders_through_full_draw() {
    let mut app = App::new();
    app.show_help = true;
    let buf = render(&mut app, 120, 40);
    assert!(buf.contains("Getting Started"));
}

#[test]
fn tutorial_overlay_renders_through_full_draw() {
    let mut app = App::new();
    app.tutorial_step = Some(0);
    let buf = render(&mut app, 120, 40);
    assert!(buf.contains("tutorial"));
    assert!(buf.contains("Welcome"));
}

#[test]
fn command_bar_focus_shows_prompt_through_full_draw() {
    let mut app = App::new();
    app.open_command_bar();
    app.command_text.push_str("help");
    app.command_cursor = app.command_text.chars().count();
    let buf = render(&mut app, 120, 40);
    assert!(buf.contains(":help"));
}

#[test]
fn log_pane_renders_when_toggled_in_improv() {
    let mut app = App::new();
    app.toggle_mode();
    app.show_log = true;
    let buf = render(&mut app, 120, 40);
    assert!(
        buf.contains("log") || buf.contains("messages"),
        "expected log overlay; got: {buf}"
    );
}

// ---------------------------------------------------------------------------
// Comprehensive widget coverage: drive every modal / overlay to its
// open state and render. A panic in any draw path surfaces here.
// ---------------------------------------------------------------------------

#[test]
fn diagnostic_pane_renders() {
    let mut app = App::new();
    app.show_diagnostic = true;
    let _ = render(&mut app, 120, 40);
}

#[test]
fn spectrum_overlay_renders() {
    let mut app = App::new();
    app.show_spectrum = true;
    let _ = render(&mut app, 130, 40);
}

#[test]
fn lufs_overlay_renders() {
    let mut app = App::new();
    app.show_lufs = true;
    let _ = render(&mut app, 130, 40);
}

#[test]
fn scope_overlay_renders() {
    let mut app = App::new();
    app.show_scope = true;
    let _ = render(&mut app, 130, 40);
}

#[test]
fn midi_monitor_overlay_renders() {
    let mut app = App::new();
    app.show_midi_monitor = true;
    let _ = render(&mut app, 130, 40);
}

#[test]
fn plugin_pane_overlay_renders() {
    let mut app = App::new();
    app.show_plugin_pane = true;
    let _ = render(&mut app, 130, 40);
}

#[test]
fn instrument_picker_overlay_renders() {
    // Directly flag the picker open (no `toggle_instrument_picker`)
    // because the toggle initialises plugin / device probes that
    // are racy under TestBackend. Existing buffer-snapshot tests
    // use this same pattern.
    let mut app = App::new();
    app.instrument_picker.open = true;
    let _ = render(&mut app, 130, 40);
}

#[test]
fn effect_picker_overlay_renders() {
    let mut app = App::new();
    app.effect_picker.open = true;
    let _ = render(&mut app, 130, 40);
}

#[test]
fn language_picker_overlay_renders_in_composition_mode() {
    let mut app = App::new();
    app.toggle_language_view_menu();
    let buf = render(&mut app, 130, 40);
    assert!(
        buf.contains("Language View"),
        "expected Language View popup title; got: {}",
        buf.lines().take(3).collect::<Vec<_>>().join("\n")
    );
}

#[test]
fn language_picker_overlay_renders_in_improv_mode() {
    let mut app = App::new();
    app.toggle_mode();
    app.toggle_language_view_menu();
    let buf = render(&mut app, 130, 40);
    assert!(buf.contains("Language View"));
}

#[test]
fn log_pane_renders_in_composition_mode() {
    let mut app = App::new();
    app.show_log = true;
    let _ = render(&mut app, 130, 40);
}

#[test]
fn every_overlay_concurrent_renders_without_panic() {
    // Open every non-modal overlay at once. Modal pickers (instrument,
    // effect, preset, language) are mutually exclusive at the input
    // layer but their draw paths layer; ensure stacked overlays
    // don't collide.
    let mut app = App::new();
    app.show_log = true;
    app.show_spectrum = true;
    app.show_lufs = true;
    app.show_scope = true;
    app.show_midi_monitor = true;
    app.show_plugin_pane = true;
    app.show_diagnostic = true;
    let _ = render(&mut app, 200, 60);
}

#[test]
fn loaded_program_renders_with_real_voice_count_in_composition() {
    let mut app = App::new();
    app.load_buffer("scratch", "voice v on drums = \"60 62 64 65\"\n")
        .unwrap();
    let buf = render(&mut app, 130, 40);
    // Status bar reports the voice count derived from the parsed program.
    assert!(buf.contains("voices") || buf.contains("voice"));
}

#[test]
#[ignore = "improv mode requires audio runtime initialisation; tracked separately by e2e_scenarios"]
fn loaded_program_renders_in_improv_with_session_grid() {
    let mut app = App::new();
    app.load_buffer("scratch", "voice v on drums = \"60 62 64 65\"\n")
        .unwrap();
    app.toggle_mode();
    let _ = render(&mut app, 160, 50);
}

#[test]
fn small_terminal_renders_without_panic() {
    // Minimum-size terminal: every widget must degrade gracefully
    // when constrained.
    let mut app = App::new();
    let _ = render(&mut app, 40, 12);
}

#[test]
fn extreme_aspect_ratio_renders_without_panic() {
    let mut app = App::new();
    let _ = render(&mut app, 250, 8); // very wide
    let _ = render(&mut app, 30, 80); // very tall
}

#[test]
#[ignore = "repeated mode toggles drive the audio-runtime init path which is unstable under TestBackend"]
fn switching_modes_repeatedly_renders_cleanly() {
    let mut app = App::new();
    for _ in 0..6 {
        app.toggle_mode();
        let _ = render(&mut app, 130, 40);
    }
}
