//! Source-editor pane.
//!
//! Rendering pipeline:
//!
//! 1. `app.source.lines()` is the source-of-truth buffer (a
//!    `tui_textarea::TextArea`). Key handlers in `app.rs` call
//!    `TextArea::input` to mutate it; that side of the contract is
//!    unchanged.
//! 2. Each frame we feed the buffer through
//!    [`crate::highlight::highlight_source`] to get a
//!    `Vec<Line<'static>>` of styled spans matching the VSCode
//!    extension's TextMate grammar.
//! 3. We render the styled lines as a `Paragraph` inside the
//!    pane's bordered area, with manual scroll-tracking so the
//!    cursor stays visible.
//! 4. When the source pane is focused, we position the terminal
//!    cursor at the textarea's `(row, col)` so editing feels native.

use ratatui::Frame;
use ratatui::layout::{Position, Rect};
use ratatui::widgets::{Block, Borders, Paragraph};

use crate::app::{App, Focus};
use crate::highlight;
use crate::highlight_foreign;
use crate::language_view::LanguageView;
use crate::theme::Role;

/// Render the source pane with syntax highlighting.
pub fn draw(frame: &mut Frame<'_>, area: Rect, app: &mut App) {
    let theme = &app.theme;
    let focused = matches!(app.focus, Focus::Source);
    let border_style = if focused {
        theme.style(Role::BorderActive)
    } else {
        theme.style(Role::BorderInactive)
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border_style)
        .title(" source ")
        .title_style(theme.style(Role::Motif));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let lines = match app.active_language_view {
        LanguageView::Native => highlight::highlight_source(app.source.lines(), theme),
        LanguageView::Foreign(lang) => {
            highlight_foreign::highlight_foreign(lang, app.source.lines(), theme)
        }
    };
    let (cursor_row, cursor_col) = app.source.cursor();

    let line_count = app.source.lines().len();
    let scroll_row = compute_scroll_row(line_count, cursor_row, inner.height as usize);
    let scroll_col = compute_scroll_col(cursor_col, inner.width as usize);

    // No base `.style()` — every Span carries its own foreground, and
    // setting a base would patch over those spans on terminals that
    // resolve `Style::default()` to a concrete reset code.
    let paragraph = Paragraph::new(lines)
        .scroll((scroll_row as u16, scroll_col as u16));
    frame.render_widget(paragraph, inner);

    if focused {
        let visible_row = cursor_row.saturating_sub(scroll_row);
        let visible_col = cursor_col.saturating_sub(scroll_col);
        if (visible_row as u16) < inner.height && (visible_col as u16) < inner.width {
            frame.set_cursor_position(Position {
                x: inner.x + visible_col as u16,
                y: inner.y + visible_row as u16,
            });
        }
    }
}

fn compute_scroll_row(line_count: usize, cursor_row: usize, height: usize) -> usize {
    let max_scroll = line_count.saturating_sub(height.max(1));
    let raw = (cursor_row + 1).saturating_sub(height);
    raw.min(max_scroll)
}

fn compute_scroll_col(cursor_col: usize, width: usize) -> usize {
    (cursor_col + 1).saturating_sub(width)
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
        let mut app = App::new();
        terminal.draw(|f| draw(f, f.area(), &mut app)).unwrap();
    }

    #[test]
    fn renders_without_panic_loaded() {
        let backend = TestBackend::new(120, 40);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::new();
        let _ = app.load_buffer("test", "voice v on drums = \"60 62 64 65\"\n");
        terminal.draw(|f| draw(f, f.area(), &mut app)).unwrap();
    }
}
