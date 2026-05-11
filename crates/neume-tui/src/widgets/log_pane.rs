//! Toggleable bottom panel showing recent status messages.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};

use crate::app::App;
use crate::theme::Role;

/// Render the log overlay on the bottom third of the frame.
pub fn draw(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let theme = &app.theme;
    let h = (area.height / 3).max(3);
    let panel = Rect::new(area.x, area.y + area.height - h, area.width, h);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.style(Role::BorderActive))
        .title(" log (Ctrl-L) ")
        .title_style(theme.style(Role::Device));
    let mut lines: Vec<Line<'static>> = Vec::new();
    for msg in &app.snapshot.messages {
        let style = if msg.error {
            theme.style(Role::Error)
        } else {
            theme.style(Role::ForegroundDim)
        };
        lines.push(Line::from(Span::styled(msg.text.clone(), style)));
    }
    if lines.is_empty() {
        lines.push(Line::from(Span::styled(
            "(no messages yet)".to_owned(),
            theme.style(Role::ForegroundDim),
        )));
    }
    frame.render_widget(Clear, panel);
    frame.render_widget(Paragraph::new(lines).block(block), panel);
}
