//! Composition + improv mode layouts.
//!
//! Each mode owns its layout primitives and per-mode UI state. The
//! shared [`draw`] entry point dispatches to the active mode's
//! renderer.

pub mod composition;
pub mod improv;

use ratatui::Frame;
use ratatui::layout::Rect;

use crate::app::App;
use crate::bridge::snapshot::Mode;

/// Top-level draw entry point. The App calls this once per frame; it
/// delegates to the active mode's renderer.
pub fn draw(frame: &mut Frame<'_>, app: &mut App, mode: Mode) {
    match mode {
        Mode::Composition => composition::render(frame, app),
        Mode::Improv => improv::render(frame, app),
    }
    // Popup overlay: rendered last so it lands on top of either mode.
    if app.snapshot.popup.is_some() {
        crate::widgets::genre_tree::draw(frame, frame.area(), app);
    }
    // Effect picker sits above every other panel, including popups.
    if app.effect_picker.open {
        crate::widgets::effect_picker::draw(frame, frame.area(), app);
    }
    // Undo-list modal sits above everything when open. Center it.
    if let Some(state) = app.undo_list.as_ref() {
        let area = centred(frame.area(), 70, 60);
        crate::widgets::undo_list::render(frame, area, state, &app.theme);
    }
}

/// Draw the shared overlay stack on top of whichever mode is active.
///
/// Both mode renderers call this after laying out their panels, so
/// every modal that can capture input is drawn regardless of the
/// active mode. Overlays are drawn back-to-front in the key router's
/// interception-priority order, so the last-drawn overlay is the one
/// that owns the keyboard.
pub fn draw_overlays(frame: &mut Frame<'_>, area: Rect, app: &mut App) {
    if app.show_diagnostic {
        crate::widgets::diagnostic_pane::draw(frame, area, app);
    }
    if app.show_help {
        crate::widgets::help_overlay::draw(frame, area, app);
    }
    if app.show_language_view {
        crate::widgets::language_view_picker::draw(frame, area, app);
    }
    if app.show_log {
        crate::widgets::log_pane::draw(frame, area, app);
    }
    if app.show_plugin_pane {
        crate::widgets::plugin_pane::draw(frame, area, app);
    }
    if app.show_spectrum {
        crate::widgets::spectrum::draw(frame, centered_overlay(area, 80, 60), app);
    }
    if app.show_lufs {
        crate::widgets::lufs::draw(frame, centered_overlay(area, 60, 60), app);
    }
    if app.instrument_picker.open {
        crate::widgets::instrument_picker::draw(frame, area, app);
    }
    if let Some(picker) = app.preset_picker.as_ref() {
        crate::widgets::preset_picker::draw(frame, area, picker, &app.theme);
    }
    if app.show_scope {
        crate::widgets::scope::draw(frame, scope_area(area), &app.scope, &app.theme);
    }
    if app.show_midi_monitor {
        crate::widgets::midi_monitor::draw(
            frame,
            monitor_area(area),
            &app.midi_monitor,
            &app.theme,
        );
    }
    if app.tutorial_step.is_some() {
        crate::widgets::tutorial_overlay::draw(frame, area, app);
    }
    if app.source_completion.is_open() {
        crate::widgets::completion_popup::draw(frame, area, app);
    }
}

/// Centre a `pct_w` x `pct_h` percent box inside `area`, floored to a
/// minimum readable size. Shared by the spectrum and LUFS overlays.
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

fn centred(area: ratatui::layout::Rect, pct_w: u16, pct_h: u16) -> ratatui::layout::Rect {
    let w = area.width.saturating_mul(pct_w) / 100;
    let h = area.height.saturating_mul(pct_h) / 100;
    let x = area.x + (area.width.saturating_sub(w)) / 2;
    let y = area.y + (area.height.saturating_sub(h)) / 2;
    ratatui::layout::Rect {
        x,
        y,
        width: w,
        height: h,
    }
}
