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
        .title(format!(" log ({}) ", crate::keymap::LOG.label))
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

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    #[test]
    fn renders_without_panic() {
        let backend = TestBackend::new(120, 40);
        let mut terminal = Terminal::new(backend).unwrap();
        let app = App::new();
        terminal.draw(|f| draw(f, f.area(), &app)).unwrap();
    }

    #[test]
    fn renders_empty_placeholder() {
        let backend = TestBackend::new(60, 12);
        let mut terminal = Terminal::new(backend).unwrap();
        let app = App::new();
        terminal.draw(|f| draw(f, f.area(), &app)).unwrap();
        let buf = terminal.backend().buffer();
        let mut found = false;
        for y in 0..buf.area().height {
            let mut row = String::new();
            for x in 0..buf.area().width {
                row.push_str(buf[(x, y)].symbol());
            }
            if row.contains("no messages") {
                found = true;
                break;
            }
        }
        assert!(found);
    }
}
