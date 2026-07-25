//! Genre-tree / popup overlay.
//!
//! Renders the snapshot's `popup` body (set by `:genres`, including its
//! punctuation and role-scheme namespaces, and `:recipes`) as a centred,
//! bordered, scrollable paragraph. The widget intentionally mirrors the
//! `ast_inspector` convention of using `Paragraph` + `Block` rather
//! than `tui-tree-widget` so it shares one style universe with the
//! surrounding TUI; tree-shape ASCII is provided by the command-side
//! formatter (see [`crate::commands::genres::render_tree`]).
//!
//! The popup is dismissed by pressing `Esc` (handled in [`crate::app`]).

use std::collections::VecDeque;

use ratatui::Frame;
use ratatui::layout::{Margin, Rect};
use ratatui::style::Style;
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
    let content_height = usize::from(inner.height.saturating_sub(2)).max(1);
    let content_width = inner.width.saturating_sub(2).max(1);
    // Count with the same word-boundary and styled-grapheme rules as
    // Ratatui 0.29's WordWrapper. (`Paragraph::line_count` is behind
    // an unstable feature in the workspace's Ratatui build.)
    let visual_rows = wrapped_line_count(body, content_width);
    let content = Paragraph::new(lines).wrap(Wrap { trim: false });
    let max_scroll = visual_rows.saturating_sub(content_height);
    let scroll = u16::try_from(app.popup_scroll.min(max_scroll)).unwrap_or(u16::MAX);
    let para = content.block(block).scroll((scroll, 0));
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

fn wrapped_line_count(body: &str, width: u16) -> usize {
    if width == 0 {
        return 0;
    }
    body.lines()
        .map(|line| wrapped_source_line_count(line, width))
        .sum()
}

// Mirrors the `trim: false` branch of Ratatui 0.29's WordWrapper.
// Keeping the counter in terms of `styled_graphemes` gives it the
// renderer's exact Unicode segmentation and terminal-cell widths.
fn wrapped_source_line_count(line: &str, width: u16) -> usize {
    let mut wrapped = 0;
    let mut line_width = 0_u16;
    let mut line_items = 0_usize;
    let mut word_width = 0_u16;
    let mut word_items = 0_usize;
    let mut whitespace_width = 0_u16;
    let mut whitespace = VecDeque::<u16>::new();
    let mut previous_was_non_whitespace = false;

    for grapheme in ratatui::text::Span::raw(line).styled_graphemes(Style::default()) {
        let is_whitespace = grapheme.symbol == "\u{200b}"
            || (grapheme.symbol != "\u{00a0}" && grapheme.symbol.chars().all(char::is_whitespace));
        let symbol_width =
            u16::try_from(ratatui::text::Span::raw(grapheme.symbol).width()).unwrap_or(u16::MAX);
        if symbol_width > width {
            continue;
        }

        let word_found = previous_was_non_whitespace && is_whitespace;
        let untrimmed_overflow = line_items == 0
            && word_width
                .saturating_add(whitespace_width)
                .saturating_add(symbol_width)
                > width;
        if word_found || untrimmed_overflow {
            line_items = line_items.saturating_add(whitespace.len());
            line_width = line_width.saturating_add(whitespace_width);
            line_items = line_items.saturating_add(word_items);
            line_width = line_width.saturating_add(word_width);
            whitespace.clear();
            whitespace_width = 0;
            word_items = 0;
            word_width = 0;
        }

        let line_full = line_width >= width;
        let pending_word_overflow = symbol_width > 0
            && line_width
                .saturating_add(whitespace_width)
                .saturating_add(word_width)
                >= width;
        if line_full || pending_word_overflow {
            let mut remaining = width.saturating_sub(line_width);
            wrapped += 1;
            line_items = 0;
            line_width = 0;

            while let Some(pending_width) = whitespace.front().copied() {
                if pending_width > remaining {
                    break;
                }
                whitespace_width = whitespace_width.saturating_sub(pending_width);
                remaining = remaining.saturating_sub(pending_width);
                whitespace.pop_front();
            }
            if is_whitespace && whitespace.is_empty() {
                previous_was_non_whitespace = false;
                continue;
            }
        }

        if is_whitespace {
            whitespace_width = whitespace_width.saturating_add(symbol_width);
            whitespace.push_back(symbol_width);
        } else {
            word_width = word_width.saturating_add(symbol_width);
            word_items += 1;
        }
        previous_was_non_whitespace = !is_whitespace;
    }

    if line_items == 0 && word_items == 0 && !whitespace.is_empty() {
        wrapped += 1;
    }
    line_items = line_items.saturating_add(whitespace.len());
    line_items = line_items.saturating_add(word_items);
    if line_items > 0 {
        wrapped += 1;
    } else if wrapped == 0 {
        wrapped = 1;
    }
    wrapped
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

    #[test]
    fn scroll_offset_reveals_later_popup_rows() {
        let backend = TestBackend::new(40, 10);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::new();
        app.snapshot.popup = Some(
            (0..20)
                .map(|i| format!("popup row {i:02}"))
                .collect::<Vec<_>>()
                .join("\n"),
        );
        app.popup_scroll = 10;

        terminal.draw(|f| draw(f, f.area(), &app)).unwrap();

        let rendered = terminal.backend().buffer();
        let body = (0..rendered.area().height)
            .map(|y| {
                (0..rendered.area().width)
                    .map(|x| rendered[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(!body.contains("popup row 00"));
        assert!(body.contains("popup row 10"));
    }

    #[test]
    fn scroll_reaches_last_word_wrapped_wide_unicode_row() {
        let backend = TestBackend::new(24, 9);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::new();
        app.snapshot.popup = Some(
            "opening-marker\n\
             前奏 前奏 前奏 前奏 前奏 前奏\n\
             alpha beta gamma delta epsilon zeta eta theta\n\
             one two three four five six seven\n\
             eight nine ten eleven twelve\n\
             界界 界界 界界 界界\n\
             終端-marker"
                .to_owned(),
        );
        app.popup_scroll = usize::MAX;

        terminal.draw(|f| draw(f, f.area(), &app)).unwrap();

        let rendered = terminal.backend().buffer();
        let body = (0..rendered.area().height)
            .map(|y| {
                (0..rendered.area().width)
                    .map(|x| rendered[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            body.contains("marker"),
            "the final wide-character row must be reachable at maximum scroll:\n{body}"
        );
        assert!(!body.contains("opening-marker"));
    }

    #[test]
    fn ratatui_line_count_honors_words_and_terminal_cell_width() {
        assert_eq!(wrapped_line_count("alpha beta gamma", 10), 2);
        assert_eq!(wrapped_line_count("界界 界界", 5), 2);
        assert_eq!(wrapped_line_count("e\u{301} e\u{301}", 2), 2);
    }
}
