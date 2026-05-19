//! Improv mode: Ableton-style clip grid + meters + handler / lens.

use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};

use neume_live::LaunchQuantize;

use crate::app::App;
use crate::widgets;

/// Improv-mode UI state: grid cursor, current launch quantization,
/// last tap-tempo samples.
#[derive(Clone, Debug)]
pub struct ImprovMode {
    /// Track-row index under the grid cursor.
    pub cursor_row: usize,
    /// Scene-column index under the grid cursor.
    pub cursor_col: usize,
    /// Current launch quantization.
    pub quantize: LaunchQuantize,
    /// Most recent tap-tempo sample timestamps in seconds since epoch.
    pub tap_samples: Vec<f64>,
}

impl Default for ImprovMode {
    fn default() -> Self {
        Self {
            cursor_row: 0,
            cursor_col: 0,
            quantize: LaunchQuantize::Bar,
            tap_samples: Vec::new(),
        }
    }
}

impl ImprovMode {
    /// Fresh improv state.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Track index of the cursor, clamped to `track_count`.
    #[must_use]
    pub fn cursor_track(&self, track_count: usize) -> usize {
        if track_count == 0 {
            0
        } else {
            self.cursor_row.min(track_count - 1)
        }
    }

    /// Scene index of the cursor, clamped to `scene_count`.
    #[must_use]
    pub fn cursor_scene(&self, scene_count: usize) -> usize {
        if scene_count == 0 {
            0
        } else {
            self.cursor_col.min(scene_count - 1)
        }
    }

    /// Move the cursor up one row.
    pub fn cursor_up(&mut self) {
        self.cursor_row = self.cursor_row.saturating_sub(1);
    }

    /// Move the cursor down one row, capped at `track_count - 1`.
    pub fn cursor_down(&mut self, track_count: usize) {
        if track_count == 0 {
            return;
        }
        self.cursor_row = (self.cursor_row + 1).min(track_count - 1);
    }

    /// Move the cursor left one column.
    pub fn cursor_left(&mut self) {
        self.cursor_col = self.cursor_col.saturating_sub(1);
    }

    /// Move the cursor right one column, capped at `scene_count - 1`.
    pub fn cursor_right(&mut self, scene_count: usize) {
        if scene_count == 0 {
            return;
        }
        self.cursor_col = (self.cursor_col + 1).min(scene_count - 1);
    }

    /// Cycle the launch quantization through the canonical sequence.
    pub fn cycle_quantize(&mut self) {
        self.quantize = match self.quantize {
            LaunchQuantize::None => LaunchQuantize::Sixteenth,
            LaunchQuantize::Sixteenth => LaunchQuantize::Beat,
            LaunchQuantize::Beat => LaunchQuantize::HalfBar,
            LaunchQuantize::HalfBar => LaunchQuantize::Bar,
            LaunchQuantize::Bar => LaunchQuantize::None,
        };
    }

    /// Record a tap-tempo sample (seconds since epoch). Returns the
    /// running BPM estimate over the last four taps, if there are
    /// enough samples.
    pub fn record_tap(&mut self, at_seconds: f64) -> Option<f64> {
        // Drop samples older than 4 seconds; they belong to a
        // different intent.
        self.tap_samples.retain(|t| at_seconds - *t < 4.0);
        self.tap_samples.push(at_seconds);
        if self.tap_samples.len() < 2 {
            return None;
        }
        // Average interval between successive samples.
        let mut sum = 0.0;
        let mut count = 0.0;
        for w in self.tap_samples.windows(2) {
            sum += w[1] - w[0];
            count += 1.0;
        }
        let mean = sum / count;
        if mean <= 0.0 {
            return None;
        }
        Some(60.0 / mean)
    }
}

/// Render the improv layout.
pub fn render(frame: &mut Frame<'_>, app: &mut App) {
    let area = frame.area();
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),     // transport bar
            Constraint::Min(8),        // grid + mixer
            Constraint::Length(5),     // handler pane
            Constraint::Length(3),     // lens chain
            Constraint::Length(3),     // command bar
            Constraint::Length(1),     // status
        ])
        .split(area);

    widgets::transport_bar::draw(frame, chunks[0], app);

    let middle = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(70), Constraint::Percentage(30)])
        .split(chunks[1]);
    widgets::session_grid::draw(frame, middle[0], app);
    widgets::meter_strip::draw(frame, middle[1], app);

    widgets::handler_pane::draw(frame, chunks[2], app);
    widgets::lens_chain::draw(frame, chunks[3], app);
    widgets::command_bar::draw(frame, chunks[4], app);
    widgets::status_bar::draw(frame, chunks[5], app);

    if app.show_diagnostic {
        widgets::diagnostic_pane::draw(frame, area, app);
    }
    if app.show_help {
        widgets::help_overlay::draw(frame, area, app);
    }
    if app.show_language_view {
        widgets::language_view_picker::draw(frame, area, app);
    }
    if app.show_log {
        widgets::log_pane::draw(frame, area, app);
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

fn centered_overlay(area: Rect, pct_w: u16, pct_h: u16) -> Rect {
    let w = (u32::from(area.width) * u32::from(pct_w) / 100).max(20) as u16;
    let h = (u32::from(area.height) * u32::from(pct_h) / 100).max(8) as u16;
    let x = area.x + (area.width.saturating_sub(w)) / 2;
    let y = area.y + (area.height.saturating_sub(h)) / 2;
    Rect::new(x, y, w.min(area.width), h.min(area.height))
}

/// Reserve the upper-right quadrant of `area` for the scope overlay.
fn scope_area(area: Rect) -> Rect {
    let w = (area.width / 2).max(20);
    let h = (area.height / 3).max(8);
    let x = area.x + area.width.saturating_sub(w);
    let y = area.y;
    Rect {
        x,
        y,
        width: w,
        height: h,
    }
}

/// Reserve the lower-half band for the MIDI monitor overlay.
fn monitor_area(area: Rect) -> Rect {
    let h = (area.height / 2).max(10);
    let y = area.y + area.height.saturating_sub(h);
    Rect {
        x: area.x,
        y,
        width: area.width,
        height: h,
    }
}
