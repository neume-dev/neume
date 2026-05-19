//! Composition mode: source editor + AST inspector + timeline.

use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout};

use crate::app::App;
use crate::widgets;

/// Per-session state owned by composition mode.
#[derive(Clone, Debug, Default)]
pub struct CompositionMode {
    /// Highlighted bar in the timeline pane (0-based).
    pub current_bar: u32,
}

impl CompositionMode {
    /// Fresh composition state.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Advance the timeline highlight by one bar.
    pub fn bar_forward(&mut self) {
        self.current_bar = self.current_bar.saturating_add(1);
    }

    /// Step the timeline highlight back by one bar.
    pub fn bar_back(&mut self) {
        self.current_bar = self.current_bar.saturating_sub(1);
    }
}

/// Render the composition layout.
pub fn render(frame: &mut Frame<'_>, app: &mut App) {
    let area = frame.area();
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),     // title
            Constraint::Min(8),        // top split (source / ast)
            Constraint::Length(3),     // timeline
            Constraint::Length(3),     // command bar
            Constraint::Length(1),     // status
        ])
        .split(area);

    widgets::title::draw(frame, chunks[0], app);

    let top = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
        .split(chunks[1]);
    widgets::source_pane::draw(frame, top[0], app);
    widgets::ast_inspector::draw(frame, top[1], app);

    widgets::timeline::draw(frame, chunks[2], app);
    widgets::command_bar::draw(frame, chunks[3], app);
    widgets::status_bar::draw(frame, chunks[4], app);

    if app.show_diagnostic {
        widgets::diagnostic_pane::draw(frame, area, app);
    }
    if app.show_help {
        widgets::help_overlay::draw(frame, area, app);
    }
    if app.show_language_view {
        widgets::language_view_picker::draw(frame, area, app);
    }
    if app.show_plugin_pane {
        widgets::plugin_pane::draw(frame, area, app);
    }
    if app.show_spectrum {
        widgets::spectrum::draw(frame, centered_overlay(area, 80, 60), app);
    }
    if app.show_lufs {
        widgets::lufs::draw(frame, centered_overlay(area, 60, 60), app);
    }
    if app.instrument_picker.open {
        widgets::instrument_picker::draw(frame, area, app);
    }
    if let Some(picker) = app.preset_picker.as_ref() {
        widgets::preset_picker::draw(frame, area, picker, &app.theme);
    }
    if app.show_scope {
        widgets::scope::draw(frame, scope_area(area), &app.scope, &app.theme);
    }
    if app.show_midi_monitor {
        widgets::midi_monitor::draw(frame, monitor_area(area), &app.midi_monitor, &app.theme);
    }
    if app.tutorial_step.is_some() {
        widgets::tutorial_overlay::draw(frame, area, app);
    }
}

fn centered_overlay(area: ratatui::layout::Rect, pct_w: u16, pct_h: u16) -> ratatui::layout::Rect {
    let w = (u32::from(area.width) * u32::from(pct_w) / 100).max(20) as u16;
    let h = (u32::from(area.height) * u32::from(pct_h) / 100).max(8) as u16;
    let x = area.x + (area.width.saturating_sub(w)) / 2;
    let y = area.y + (area.height.saturating_sub(h)) / 2;
    ratatui::layout::Rect::new(x, y, w.min(area.width), h.min(area.height))
}

/// Reserve the upper-right quadrant of `area` for the scope overlay.
fn scope_area(area: ratatui::layout::Rect) -> ratatui::layout::Rect {
    let w = (area.width / 2).max(20);
    let h = (area.height / 3).max(8);
    let x = area.x + area.width.saturating_sub(w);
    let y = area.y;
    ratatui::layout::Rect {
        x,
        y,
        width: w,
        height: h,
    }
}

/// Reserve the lower-half band for the MIDI monitor overlay.
fn monitor_area(area: ratatui::layout::Rect) -> ratatui::layout::Rect {
    let h = (area.height / 2).max(10);
    let y = area.y + area.height.saturating_sub(h);
    ratatui::layout::Rect {
        x: area.x,
        y,
        width: area.width,
        height: h,
    }
}
