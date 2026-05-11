//! Ex-style `:`-prompt command bar.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};

use crate::app::App;
use crate::theme::Role;

/// Render the command bar.
pub fn draw(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let theme = &app.theme;
    let focused = app.command_bar_open();
    let border_style = if focused {
        theme.style(Role::BorderActive)
    } else {
        theme.style(Role::BorderInactive)
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border_style)
        .title(" command ")
        .title_style(theme.style(Role::Lens));

    let prompt = if focused { ":" } else { "" };
    let cursor = if focused { "_" } else { "" };
    let line = Line::from(vec![
        Span::styled(prompt.to_owned(), theme.style(Role::Lens)),
        Span::styled(app.command_text.clone(), theme.style(Role::Foreground)),
        Span::styled(cursor.to_owned(), theme.style(Role::Voice)),
    ]);
    frame.render_widget(Paragraph::new(line).block(block), area);
}
