//! Ableton-style track-x-scene clip grid.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};

use crate::app::{App, Focus};
use crate::theme::Role;

/// Render the session grid.
pub fn draw(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let theme = &app.theme;
    let focused = matches!(app.focus, Focus::Grid);
    let border_style = if focused {
        theme.style(Role::BorderActive)
    } else {
        theme.style(Role::BorderInactive)
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border_style)
        .title(" session grid ")
        .title_style(theme.style(Role::Section));

    let Some(session) = app.snapshot.session.as_ref() else {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                "(no session loaded)".to_owned(),
                theme.style(Role::ForegroundDim),
            )))
            .block(block),
            area,
        );
        return;
    };

    let cursor_row = app.improv.cursor_track(session.track_count());
    let cursor_col = app.improv.cursor_scene(session.scene_count());

    let mut lines: Vec<Line<'static>> = Vec::with_capacity(session.tracks.len() + 1);

    // Header row.
    let mut header = vec![Span::styled(format!(" {:>12} ", ""), theme.style(Role::ForegroundDim))];
    for scene in &session.scenes {
        header.push(Span::styled(
            format!(" {:<3} ", short(&scene.name, 3)),
            theme.style(Role::Section),
        ));
    }
    lines.push(Line::from(header));

    for (row, track) in session.tracks.iter().enumerate() {
        let mut spans = vec![Span::styled(
            format!(" {:>12} ", short(&track.name, 12)),
            theme.style(Role::Voice),
        )];
        for col in 0..session.scene_count() {
            let filled = track.has_clip(col);
            let state = app.snapshot.track_states.get(row);
            let playing = state.and_then(|s| s.playing) == Some(col);
            let pending = state.and_then(|s| s.pending) == Some(col);
            let style = pick_cell_style(theme, filled, playing, pending);
            let glyph = if !filled {
                "  ·  "
            } else if playing {
                " ▓▓▓ "
            } else if pending {
                " ░▓░ "
            } else {
                " ▓░░ "
            };
            let mut style = style;
            if focused && row == cursor_row && col == cursor_col {
                style = style.add_modifier(ratatui::style::Modifier::REVERSED);
            }
            spans.push(Span::styled(glyph.to_owned(), style));
        }
        lines.push(Line::from(spans));
    }
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

fn pick_cell_style(theme: &crate::theme::Theme, filled: bool, playing: bool, pending: bool) -> Style {
    if playing {
        theme.style(Role::Playing)
    } else if pending {
        theme.style(Role::Pending)
    } else if filled {
        theme.style(Role::Section)
    } else {
        theme.style(Role::EmptyCell)
    }
}

fn short(s: &str, width: usize) -> String {
    if s.chars().count() <= width {
        s.to_owned()
    } else {
        s.chars().take(width.saturating_sub(1)).collect::<String>() + "…"
    }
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
