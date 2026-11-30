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
            Constraint::Length(1), // title
            Constraint::Min(8),    // top split (source / ast)
            Constraint::Length(3), // timeline
            Constraint::Length(3), // command bar
            Constraint::Length(1), // status
        ])
        .split(area);

    widgets::title::draw(frame, chunks[0], app);

    let top = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
        .split(chunks[1]);
    widgets::source_pane::draw(frame, top[0], app);
    if app.structure_view.pane() == crate::structure_view::StructurePane::Outline {
        widgets::ast_inspector::draw(frame, top[1], app);
    } else {
        widgets::structure_inspector::draw(frame, top[1], app);
    }

    widgets::timeline::draw(frame, chunks[2], app);
    widgets::command_bar::draw(frame, chunks[3], app);
    widgets::status_bar::draw(frame, chunks[4], app);

    super::draw_overlays(frame, area, app);
}
