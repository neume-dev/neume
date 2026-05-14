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
