//! Single-line title at the top of every mode.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::app::App;
use crate::bridge::snapshot::Mode;
use crate::theme::Role;

/// Render the mode-dependent title bar.
pub fn draw(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let theme = &app.theme;
    let mode_label = match app.snapshot.mode {
        Mode::Composition => "neume composition",
        Mode::Improv => "neume improv",
    };
    let next_label = match app.snapshot.mode {
        Mode::Composition => "F2 improv",
        Mode::Improv => "F2 compose",
    };
    let modified = if app.modified { " (modified)" } else { "" };
    let label = app.label_for_status();

    let line = Line::from(vec![
        Span::styled(format!(" {mode_label} "), theme.style(Role::Voice)),
        Span::styled(" │ ", theme.style(Role::ForegroundDim)),
        Span::styled(label, theme.style(Role::Section)),
        Span::styled(modified.to_owned(), theme.style(Role::Alert)),
        Span::raw("  "),
        Span::styled(next_label, theme.style(Role::ForegroundDim)),
    ]);
    frame.render_widget(
        Paragraph::new(line).style(Style::default()),
        area,
    );
}
