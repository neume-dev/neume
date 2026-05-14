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

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    fn buffer_to_string(buf: &ratatui::buffer::Buffer) -> String {
        let mut out = String::new();
        for y in 0..buf.area().height {
            for x in 0..buf.area().width {
                out.push_str(buf[(x, y)].symbol());
            }
            out.push('\n');
        }
        out
    }

    #[test]
    fn renders_without_panic() {
        let backend = TestBackend::new(120, 40);
        let mut terminal = Terminal::new(backend).unwrap();
        let app = App::new();
        terminal
            .draw(|f| draw(f, f.area(), &app))
            .unwrap();
        let s = buffer_to_string(terminal.backend().buffer());
        assert!(s.contains("neume composition"));
    }
}
