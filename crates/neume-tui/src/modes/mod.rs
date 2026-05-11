//! Composition + improv mode layouts.
//!
//! Each mode owns its layout primitives and per-mode UI state. The
//! shared [`draw`] entry point dispatches to the active mode's
//! renderer.

pub mod composition;
pub mod improv;

use ratatui::Frame;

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
}
