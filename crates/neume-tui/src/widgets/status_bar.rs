//! Single-line status bar.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::app::App;
use crate::theme::Role;

/// Render the status bar.
pub fn draw(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let theme = &app.theme;
    let stmts = app
        .snapshot
        .program
        .as_ref()
        .map_or(0, |p| p.statements.len());
    let voices = app
        .snapshot
        .schedule
        .as_ref()
        .map_or(0, |s| s.voices.len());
    let msg = app
        .snapshot
        .last_message()
        .cloned();
    let mut spans = vec![
        Span::styled(format!(" {stmts} stmts "), theme.style(Role::ForegroundDim)),
        Span::styled(format!(" {voices} voices "), theme.style(Role::Voice)),
        Span::styled(
            format!(" focus={} ", app.focus_label()),
            theme.style(Role::ForegroundDim),
        ),
        Span::styled(" F1 help ", theme.style(Role::ForegroundDim)),
    ];
    if let Some(m) = msg {
        let style = if m.error {
            theme.style(Role::Error)
        } else {
            theme.style(Role::StatusOk)
        };
        spans.push(Span::styled(format!(" • {} ", m.text), style));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}
