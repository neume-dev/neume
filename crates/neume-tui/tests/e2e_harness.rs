//! Shared harness for the `e2e_*` end-to-end TUI integration tests.
//!
//! [`E2eApp`] wraps a live [`App`] and a ratatui [`TestBackend`] so
//! tests can script `InputEvent` sequences and assert on the rendered
//! buffer text, the same surface a human operator sees.
//!
//! This file is a `tests/` common module; it is included from each
//! `e2e_*.rs` via `mod e2e_harness;`. It is therefore allowed to be
//! "unused" from any single binary's perspective.

#![allow(dead_code, unreachable_pub)]

use std::path::Path;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::Terminal;
use ratatui::backend::TestBackend;

use neume_live::LiveRuntime;
use neume_tui::App;
use neume_tui::event::{InputEvent, key};

/// A scripted `App + TestBackend` pair. Every method returns `&mut
/// Self` so tests read as fluent UI scripts.
pub struct E2eApp {
    app: App,
    terminal: Terminal<TestBackend>,
}

impl E2eApp {
    /// Build a fresh app with a `width x height` test-backed terminal.
    pub fn new(width: u16, height: u16) -> Self {
        // Stop the instrument picker from kicking a real-plugin scan
        // on a background thread during integration tests: some
        // installed CLAP / VST3 plugins call `abort()` during
        // non-host-driven inspection, taking the test process with
        // them well after the offending test has reported `ok`.
        neume_tui::widgets::instrument_picker::skip_plugin_scan_for_tests();
        let backend = TestBackend::new(width, height);
        let terminal = Terminal::new(backend).expect("test terminal");
        Self {
            app: App::new(),
            terminal,
        }
    }

    /// Open a fixture file through the same code path the binary uses.
    pub fn open(&mut self, path: &Path) -> &mut Self {
        self.app
            .open(path)
            .unwrap_or_else(|e| panic!("open {} failed: {e}", path.display()));
        self
    }

    /// Load a literal source string (no file on disk).
    pub fn load_source(&mut self, src: &str) -> &mut Self {
        self.app
            .load_buffer("scratch", src)
            .expect("load_buffer failed");
        self
    }

    /// Dispatch a single key event through the App keymap.
    pub fn press(&mut self, ev: &InputEvent) -> &mut Self {
        self.app.handle_event(ev);
        self
    }

    /// Type a literal text string as a series of `Char` events. Every
    /// character is sent through the same `handle_event` path as a
    /// real key press; modifier-free.
    pub fn type_text(&mut self, s: &str) -> &mut Self {
        for ch in s.chars() {
            self.app.handle_event(&key(KeyCode::Char(ch)));
        }
        self
    }

    /// Send `:`, then each character of `line`, then `Enter`. The
    /// command bar's submit handler closes the bar and runs the line.
    pub fn run_command(&mut self, line: &str) -> &mut Self {
        self.app.handle_event(&key(KeyCode::Char(':')));
        for ch in line.chars() {
            self.app.handle_event(&key(KeyCode::Char(ch)));
        }
        self.app.handle_event(&key(KeyCode::Enter));
        self
    }

    /// Pump `n` synthetic ticks through the live runtime so background
    /// state (transport tick, plugin discovery, project drift)
    /// converges. Each tick is the same shape as the real 30 Hz run
    /// loop tick, minus the input recv arm.
    pub fn pump_ticks(&mut self, n: usize) -> &mut Self {
        for _ in 0..n {
            self.app.pump_runtime_commands();
            self.app.refresh_runtime_snapshot();
            self.app.collect_finished_recordings();
            self.app.pump_instrument_picker();
            self.app.pump_monitors();
        }
        self
    }

    /// Render one frame into the `TestBackend`.
    pub fn render(&mut self) -> &mut Self {
        self.app.render(&mut self.terminal).expect("render failed");
        self
    }

    /// Return the current backend buffer as a flat newline-separated
    /// string of cell symbols.
    #[must_use]
    pub fn screen(&self) -> String {
        let buffer = self.terminal.backend().buffer().clone();
        let mut out = String::new();
        for y in 0..buffer.area.height {
            for x in 0..buffer.area.width {
                if let Some(cell) = buffer.cell((x, y)) {
                    out.push_str(cell.symbol());
                }
            }
            out.push('\n');
        }
        out
    }

    /// Assert the current screen contains `needle`. Panics with the
    /// full screen on mismatch so failures are diagnosable.
    pub fn assert_screen_contains(&self, needle: &str) -> &Self {
        let s = self.screen();
        assert!(s.contains(needle), "screen missing `{needle}`:\n{s}");
        self
    }

    /// Assert the current screen does not contain `needle`.
    pub fn assert_screen_excludes(&self, needle: &str) -> &Self {
        let s = self.screen();
        assert!(
            !s.contains(needle),
            "screen unexpectedly contained `{needle}`:\n{s}"
        );
        self
    }

    /// Assert the most-recently-pushed status message has the expected
    /// error flag and contains `needle`.
    pub fn assert_status(&self, error: bool, needle: &str) -> &Self {
        let last = self
            .app
            .snapshot
            .last_message()
            .unwrap_or_else(|| panic!("no status message; expected one containing `{needle}`"));
        assert_eq!(
            last.error, error,
            "status error flag mismatch (want {error}); message=`{}`",
            last.text
        );
        assert!(
            last.text.contains(needle),
            "status `{}` did not contain `{needle}`",
            last.text
        );
        self
    }

    /// Borrow the underlying [`App`] for assertions that need to read
    /// internal state directly (focus, snapshot, source buffer).
    #[must_use]
    pub fn app(&self) -> &App {
        &self.app
    }

    /// Mutable accessor for assertions that need to install fixtures
    /// (e.g. a `WindowManagerHandle` for the `M-g` test) without
    /// re-routing through public APIs.
    pub fn app_mut(&mut self) -> &mut App {
        &mut self.app
    }

    /// Borrow the [`LiveRuntime`] if one is attached.
    #[must_use]
    pub fn runtime(&self) -> Option<&LiveRuntime> {
        self.app.runtime.as_ref()
    }
}

/// Build a synthetic key event with no modifiers. Re-exported from
/// `neume_tui::event` for test ergonomics.
#[must_use]
pub fn k(code: KeyCode) -> InputEvent {
    key(code)
}

/// Build a synthetic key event with modifiers.
#[must_use]
pub fn k_mod(code: KeyCode, mods: KeyModifiers) -> InputEvent {
    InputEvent::Key(KeyEvent::new(code, mods))
}

#[cfg(test)]
mod language_view_tests {
    use super::*;
    use crossterm::event::{KeyCode, KeyModifiers};
    use neume_foreign::Language;
    use neume_foreign::routes::{RouteCapability, RouteDescriptor};
    use neume_tui::language_view::LanguageView;

    fn score_harness() -> E2eApp {
        let mut harness = E2eApp::new(120, 40);
        harness
            .app_mut()
            .load_buffer(
                "picker.neu",
                "@bpm 120\nvoice lead on synth = \"c4 e4 g4 b4\"\n",
            )
            .expect("load score witness");
        harness
    }

    fn lilypond_score() -> RouteDescriptor {
        RouteDescriptor {
            capability: RouteCapability::Score,
            target: Language::Lilypond,
        }
    }

    fn move_to(harness: &mut E2eApp, route: RouteDescriptor) {
        let position = harness
            .app()
            .language_view_menu
            .entries
            .iter()
            .position(|entry| *entry == route)
            .expect("route in picker");
        while harness.app().language_view_menu.selected != position {
            harness.press(&k(KeyCode::Down));
        }
    }

    #[test]
    fn ctrl_shift_l_opens_the_picker() {
        let mut h = E2eApp::new(120, 40);
        assert!(!h.app_mut().show_language_view);
        // Some terminals send uppercase 'L' with CONTROL; emulate that.
        h.press(&k_mod(KeyCode::Char('L'), KeyModifiers::CONTROL));
        assert!(h.app_mut().show_language_view);
    }

    #[test]
    fn ctrl_shift_l_lowercase_form_also_opens() {
        let mut h = E2eApp::new(120, 40);
        h.press(&k_mod(
            KeyCode::Char('l'),
            KeyModifiers::CONTROL | KeyModifiers::SHIFT,
        ));
        assert!(h.app_mut().show_language_view);
    }

    #[test]
    fn picker_moves_down_with_arrow_keys() {
        let mut h = score_harness();
        h.press(&k_mod(KeyCode::Char('L'), KeyModifiers::CONTROL));
        let start = h.app_mut().language_view_menu.selected;
        let len = h.app().language_view_menu.entries.len();
        assert!(len > 1);
        h.press(&k(KeyCode::Down));
        assert_eq!(h.app_mut().language_view_menu.selected, (start + 1) % len);
    }

    #[test]
    fn enter_confirms_selection_and_closes_picker() {
        let mut h = score_harness();
        h.press(&k_mod(KeyCode::Char('L'), KeyModifiers::CONTROL));
        move_to(&mut h, lilypond_score());
        h.press(&k(KeyCode::Enter));
        assert!(!h.app_mut().show_language_view);
        assert_eq!(h.app_mut().active_language_view, LanguageView::Lilypond);
    }

    #[test]
    fn esc_closes_picker_without_changing_active_view() {
        let mut h = score_harness();
        let before = h.app_mut().active_language_view;
        h.press(&k_mod(KeyCode::Char('L'), KeyModifiers::CONTROL));
        h.press(&k(KeyCode::Down));
        h.press(&k(KeyCode::Down));
        h.press(&k(KeyCode::Esc));
        assert!(!h.app_mut().show_language_view);
        assert_eq!(h.app_mut().active_language_view, before);
    }

    #[test]
    fn picker_opens_with_cursor_on_active_view() {
        let mut h = score_harness();
        // First switch to Lilypond.
        h.press(&k_mod(KeyCode::Char('L'), KeyModifiers::CONTROL));
        move_to(&mut h, lilypond_score());
        h.press(&k(KeyCode::Enter));
        assert_eq!(h.app_mut().active_language_view, LanguageView::Lilypond);
        // Now re-open the picker. The cursor should be on Lilypond.
        h.press(&k_mod(KeyCode::Char('L'), KeyModifiers::CONTROL));
        let expected = h
            .app()
            .language_view_menu
            .entries
            .iter()
            .position(|route| *route == lilypond_score())
            .unwrap();
        assert_eq!(h.app_mut().language_view_menu.selected, expected);
    }
}
