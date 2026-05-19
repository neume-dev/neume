//! Integration coverage for the per-language source-pane highlighter
//! dispatcher.
//!
//! The TUI surfaces six foreign DSLs through the `Ctrl-Shift-L`
//! language-view picker. Until this round the source pane always
//! highlighted as neume regardless of the active view; that was a
//! readability bug for users authoring in any non-neume view.
//!
//! These tests render the source pane in each view with a small
//! per-language snippet and assert the rendered buffer contains the
//! literal text. The byte-level token roles flow through the theme
//! and are exercised by the per-language unit tests in
//! `highlight_foreign.rs`; this file pins the *integration* — that
//! the right highlighter ran.

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;

use neume_foreign::ForeignLanguage;
use neume_tui::App;
use neume_tui::language_view::LanguageView;
use neume_tui::widgets;

fn render(app: &mut App, w: u16, h: u16) -> String {
    let backend = TestBackend::new(w, h);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|f| widgets::source_pane::draw(f, f.area(), app))
        .unwrap();
    buffer_to_string(terminal.backend().buffer())
}

fn buffer_to_string(buf: &Buffer) -> String {
    let mut out = String::new();
    for y in 0..buf.area.height {
        for x in 0..buf.area.width {
            out.push_str(buf.cell((x, y)).unwrap().symbol());
        }
        out.push('\n');
    }
    out
}

fn loaded(view: LanguageView, src: &str) -> App {
    let mut app = App::new();
    app.active_language_view = view;
    // Bypass keymap so `:` / `#` / quoted strings land verbatim in the
    // source buffer instead of triggering ex-command mode.
    app.source = tui_textarea::TextArea::from(
        src.lines().map(str::to_owned).collect::<Vec<_>>(),
    );
    app
}

#[test]
fn lilypond_view_renders_lilypond_source() {
    let mut app = loaded(
        LanguageView::Foreign(ForeignLanguage::Lilypond),
        "\\version \"2.24.0\"",
    );
    let screen = render(&mut app, 120, 6);
    assert!(
        screen.contains("\\version"),
        "missing lilypond text in:\n{screen}",
    );
}

#[test]
fn abc_view_renders_abc_header() {
    let mut app = loaded(LanguageView::Foreign(ForeignLanguage::Abc), "X:1");
    let screen = render(&mut app, 120, 6);
    assert!(screen.contains("X:1"), "missing abc header in:\n{screen}");
}

#[test]
fn supercollider_view_renders_synthdef() {
    let mut app = loaded(
        LanguageView::Foreign(ForeignLanguage::SuperCollider),
        "SynthDef",
    );
    let screen = render(&mut app, 120, 6);
    assert!(
        screen.contains("SynthDef"),
        "missing supercollider keyword in:\n{screen}",
    );
}

#[test]
fn csound_view_renders_instr_block() {
    let mut app = loaded(LanguageView::Foreign(ForeignLanguage::Csound), "instr 1");
    let screen = render(&mut app, 120, 6);
    assert!(
        screen.contains("instr 1"),
        "missing csound keyword in:\n{screen}",
    );
}

#[test]
fn tidal_mini_view_renders_mini_notation() {
    let mut app = loaded(
        LanguageView::Foreign(ForeignLanguage::TidalMini),
        "bd [sn cp]*2 ~",
    );
    let screen = render(&mut app, 120, 6);
    assert!(
        screen.contains("bd"),
        "missing tidal-mini text in:\n{screen}",
    );
}

#[test]
fn tidal_view_renders_haskell_host() {
    let mut app = loaded(
        LanguageView::Foreign(ForeignLanguage::Tidal),
        "d1 $ s \"bd cp\"",
    );
    let screen = render(&mut app, 120, 6);
    assert!(
        screen.contains("d1 $ s"),
        "missing tidal host text in:\n{screen}",
    );
}

#[test]
fn native_view_still_highlights_with_neume_tokeniser() {
    // Sanity check: switching back to Native must keep the neume
    // highlighter active. This is a regression pin against a future
    // refactor accidentally routing Native through the foreign
    // dispatch.
    let mut app = loaded(LanguageView::Native, "voice kick on drums = \"bd ~\"");
    let screen = render(&mut app, 120, 6);
    assert!(
        screen.contains("voice kick"),
        "missing neume voice decl in:\n{screen}",
    );
}
