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

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    fn row_strings(buf: &ratatui::buffer::Buffer) -> Vec<String> {
        let mut rows = Vec::new();
        for y in 0..buf.area().height {
            let mut row = String::new();
            for x in 0..buf.area().width {
                row.push_str(buf[(x, y)].symbol());
            }
            rows.push(row);
        }
        rows
    }

    #[test]
    fn renders_without_panic() {
        let backend = TestBackend::new(120, 40);
        let mut terminal = Terminal::new(backend).unwrap();
        let app = App::new();
        terminal.draw(|f| draw(f, f.area(), &app)).unwrap();
        assert!(
            row_strings(terminal.backend().buffer())
                .iter()
                .any(|r| r.contains("command"))
        );
    }

    #[test]
    fn renders_prompt_when_open() {
        let backend = TestBackend::new(120, 5);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::new();
        app.open_command_bar();
        app.command_text.push_str("help");
        terminal.draw(|f| draw(f, f.area(), &app)).unwrap();
        let rows = row_strings(terminal.backend().buffer());
        assert!(rows.iter().any(|r| r.contains(":help")));
    }
}
