//! Genre-tree / popup overlay.
//!
//! Renders the snapshot's `popup` body (set by `:genres list / show /
//! tree / compose / path` and `:recipes`) as a centred, bordered,
//! scrollable paragraph. The widget intentionally mirrors the
//! `ast_inspector` convention of using `Paragraph` + `Block` rather
//! than `tui-tree-widget` so it shares one style universe with the
//! surrounding TUI; tree-shape ASCII is provided by the command-side
//! formatter (see [`crate::commands::genres::render_tree`]).
//!
//! The popup is dismissed by pressing `Esc` (handled in [`crate::app`]).

use ratatui::Frame;
use ratatui::layout::{Margin, Rect};
use ratatui::text::Line;
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};

use crate::app::App;
use crate::theme::Role;

/// Render the popup overlay (if any) over the centre of `area`.
pub fn draw(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let Some(body) = app.snapshot.popup.as_ref() else {
        return;
    };
    let theme = &app.theme;
    let inner = centred(area, 0.85, 0.8);
    // Background clear so the popup feels solid.
    frame.render_widget(Block::default().style(theme.style(Role::Panel)), inner);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.style(Role::BorderActive))
        .title(" genres ")
        .title_style(theme.style(Role::Section));
    let lines: Vec<Line<'static>> = body
        .lines()
        .map(|l| {
            Line::from(ratatui::text::Span::styled(
                l.to_owned(),
                theme.style(Role::Foreground),
            ))
        })
        .collect();
    let para = Paragraph::new(lines)
        .block(block)
        .wrap(Wrap { trim: false });
    let body_area = inner.inner(Margin {
        horizontal: 0,
        vertical: 0,
    });
    frame.render_widget(para, body_area);
}

fn centred(outer: Rect, w_ratio: f32, h_ratio: f32) -> Rect {
    let w = (f32::from(outer.width) * w_ratio).round() as u16;
    let h = (f32::from(outer.height) * h_ratio).round() as u16;
    let x = outer.x + (outer.width.saturating_sub(w)) / 2;
    let y = outer.y + (outer.height.saturating_sub(h)) / 2;
    Rect {
        x,
        y,
        width: w,
        height: h,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    #[test]
    fn renders_nothing_when_popup_empty() {
        let backend = TestBackend::new(40, 10);
        let mut terminal = Terminal::new(backend).unwrap();
        let app = App::new();
        terminal
            .draw(|f| {
                draw(f, f.area(), &app);
            })
            .unwrap();
        // Frame is just whitespace - assert via buffer cell content.
        let buf = terminal.backend().buffer();
        let cell = &buf[(0, 0)];
        assert_eq!(cell.symbol(), " ");
    }

    #[test]
    fn renders_popup_body() {
        let backend = TestBackend::new(60, 14);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::new();
        app.snapshot.popup = Some("hello genres".to_owned());
        terminal
            .draw(|f| {
                draw(f, f.area(), &app);
            })
            .unwrap();
        let buf = terminal.backend().buffer();
        let mut found = false;
        for y in 0..buf.area().height {
            let mut row = String::new();
            for x in 0..buf.area().width {
                row.push_str(buf[(x, y)].symbol());
            }
            if row.contains("hello genres") {
                found = true;
                break;
            }
        }
        assert!(found, "popup body should render somewhere in the frame");
    }

    #[test]
    fn centred_rect_inside_outer() {
        let outer = Rect {
            x: 0,
            y: 0,
            width: 100,
            height: 40,
        };
        let inner = centred(outer, 0.5, 0.5);
        assert!(inner.width <= outer.width);
        assert!(inner.height <= outer.height);
        assert!(inner.x + inner.width <= outer.x + outer.width);
        assert!(inner.y + inner.height <= outer.y + outer.height);
    }
}
