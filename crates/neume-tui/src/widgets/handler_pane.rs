//! Improv kernel state + handler trace pane.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};

use neume_dsl::Stmt;

use crate::app::{App, Focus};
use crate::theme::Role;

/// Render the handler pane.
pub fn draw(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let theme = &app.theme;
    let focused = matches!(app.focus, Focus::Handler);
    let border_style = if focused {
        theme.style(Role::BorderActive)
    } else {
        theme.style(Role::BorderInactive)
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border_style)
        .title(" kernel ")
        .title_style(theme.style(Role::Kernel));

    let kernels = collect_kernels(app);
    let lines: Vec<Line<'static>> = if kernels.is_empty() {
        vec![Line::from(Span::styled(
            "(no improv kernels declared)".to_owned(),
            theme.style(Role::ForegroundDim),
        ))]
    } else {
        let mut out = Vec::new();
        for (kind, voices, state_len, handler_len) in kernels {
            out.push(Line::from(vec![
                Span::styled(format!(" λ {kind} "), theme.style(Role::Kernel)),
                Span::styled("on ", theme.style(Role::ForegroundDim)),
                Span::styled(voices.join(", "), theme.style(Role::Voice)),
                Span::raw("  "),
                Span::styled(format!("state[{state_len}]"), theme.style(Role::Transform)),
                Span::raw("  "),
                Span::styled(
                    format!("handler[{handler_len}]"),
                    theme.style(Role::ForegroundDim),
                ),
            ]));
        }
        out
    };
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

fn collect_kernels(app: &App) -> Vec<(String, Vec<String>, usize, usize)> {
    let Some(prog) = app.snapshot.program.as_ref() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for stmt in &prog.statements {
        if let Stmt::ImprovDecl {
            kind,
            voices,
            state,
            handler,
            ..
        } = stmt
        {
            out.push((kind.clone(), voices.clone(), state.len(), handler.len()));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    #[test]
    fn renders_without_panic_empty() {
        let backend = TestBackend::new(120, 40);
        let mut terminal = Terminal::new(backend).unwrap();
        let app = App::new();
        terminal.draw(|f| draw(f, f.area(), &app)).unwrap();
    }

    #[test]
    fn renders_without_panic_loaded() {
        let backend = TestBackend::new(120, 40);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::new();
        let _ = app.load_buffer("test", "voice v on drums = \"60 62 64 65\"\n");
        terminal.draw(|f| draw(f, f.area(), &app)).unwrap();
    }
}
