//! Ableton-style track-x-scene clip grid.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};

use crate::app::{App, Focus};
use crate::theme::Role;

const TRACK_PREFIX_WIDTH: usize = 19;
const CLIP_CELL_WIDTH: usize = 5;
const CLAMP_WIDTH: usize = 6;

#[derive(Copy, Clone)]
enum GridRow {
    Group(usize),
    Track(usize),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct RowWindow {
    start: usize,
    end: usize,
    show_top: bool,
    show_bottom: bool,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct ColumnWindow {
    start: usize,
    end: usize,
    show_left: bool,
    show_right: bool,
}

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

    // Compute group membership so member tracks render with a `└─`
    // glyph under their owning group's row. Each group emits one
    // header row (no clip cells), followed by its member tracks
    // indented; tracks not in any group render at the top level
    // without a glyph.
    let mut group_for_track: Vec<Option<usize>> = vec![None; session.tracks.len()];
    for (gi, g) in session.groups.iter().enumerate() {
        for member in &g.members {
            if let Some(idx) = session.tracks.iter().position(|t| &t.name == member) {
                group_for_track[idx] = Some(gi);
            }
        }
    }

    let display_rows = (0..session.groups.len())
        .map(GridRow::Group)
        .chain((0..session.tracks.len()).map(GridRow::Track))
        .collect::<Vec<_>>();
    let cursor_display_row = session.groups.len().saturating_add(cursor_row);
    let row_capacity = usize::from(area.height.saturating_sub(2)).saturating_sub(1);
    let row_window = row_window(display_rows.len(), cursor_display_row, row_capacity);

    let cell_width = usize::from(area.width.saturating_sub(2)).saturating_sub(TRACK_PREFIX_WIDTH);
    let col_window = column_window(session.scene_count(), cursor_col, cell_width);
    let mut lines: Vec<Line<'static>> = Vec::with_capacity(usize::from(area.height));

    // The scene header follows the same horizontal viewport as the
    // clip rows, so a cursor on a far-right scene remains labelled.
    let mut header = vec![Span::styled(
        " ".repeat(TRACK_PREFIX_WIDTH),
        theme.style(Role::ForegroundDim),
    )];
    push_left_clamp(&mut header, col_window.show_left, theme);
    for scene in &session.scenes[col_window.start..col_window.end] {
        header.push(Span::styled(
            display_cell(&scene.name, 3),
            theme.style(Role::Section),
        ));
    }
    push_right_clamp(&mut header, col_window.show_right, theme);
    lines.push(Line::from(header));

    if row_window.show_top {
        lines.push(clamp_row(
            true,
            hidden_track_count(&display_rows[..row_window.start]),
            row_window.start,
            theme,
        ));
    }

    for display_row in &display_rows[row_window.start..row_window.end] {
        match *display_row {
            GridRow::Group(group) => {
                let group = &session.groups[group];
                let tag = if group.submix { "submix" } else { "vca" };
                let name = display_truncate(&format!("{tag} {}", group.name), 12);
                let label = format!(
                    " {} {}",
                    display_pad_left(&name, 12),
                    " ".repeat(TRACK_PREFIX_WIDTH - 14)
                );
                lines.push(Line::from(vec![Span::styled(
                    label,
                    theme.style(Role::Section),
                )]));
            }
            GridRow::Track(row) => {
                let track = &session.tracks[row];
                let label = if group_for_track[row].is_some() {
                    display_truncate(&format!("\u{2514}\u{2500} {}", track.name), 12)
                } else {
                    display_truncate(&track.name, 12)
                };
                let label_text = format!(" {} ", display_pad_left(&label, 12));
                let mut spans = vec![Span::styled(label_text, theme.style(Role::Voice))];
                // Mute / solo / arm badges. Each glyph shows its letter when the
                // flag is active (read from the UI-side per-track mirror) and a
                // dim dot when inactive.
                let mixer = app.snapshot.track_states.get(row);
                let badge = |active: bool, glyph: &str| {
                    if active {
                        Span::styled(glyph.to_owned(), theme.style(Role::Playing))
                    } else {
                        Span::styled("\u{00b7}".to_owned(), theme.style(Role::EmptyCell))
                    }
                };
                spans.push(Span::raw(" "));
                spans.push(badge(mixer.is_some_and(|s| s.mute), "M"));
                spans.push(badge(mixer.is_some_and(|s| s.solo), "S"));
                spans.push(badge(mixer.is_some_and(|s| s.armed), "R"));
                spans.push(Span::raw(" "));
                push_left_clamp(&mut spans, col_window.show_left, theme);
                for col in col_window.start..col_window.end {
                    let filled = track.has_clip(col);
                    let state = app.snapshot.track_states.get(row);
                    let playing = state.and_then(|s| s.playing) == Some(col);
                    let pending = state.and_then(|s| s.pending) == Some(col);
                    let mut style = pick_cell_style(theme, filled, playing, pending);
                    let glyph = if !filled {
                        "  ·  "
                    } else if playing {
                        " ▓▓▓ "
                    } else if pending {
                        " ░▓░ "
                    } else {
                        " ▓░░ "
                    };
                    if focused && row == cursor_row && col == cursor_col {
                        style = style.add_modifier(ratatui::style::Modifier::REVERSED);
                    }
                    spans.push(Span::styled(glyph.to_owned(), style));
                }
                push_right_clamp(&mut spans, col_window.show_right, theme);
                lines.push(Line::from(spans));
            }
        }
    }

    if row_window.show_bottom {
        lines.push(clamp_row(
            false,
            hidden_track_count(&display_rows[row_window.end..]),
            display_rows.len().saturating_sub(row_window.end),
            theme,
        ));
    }
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

fn row_window(total: usize, cursor: usize, capacity: usize) -> RowWindow {
    if total == 0 || capacity == 0 {
        return RowWindow {
            start: 0,
            end: 0,
            show_top: false,
            show_bottom: false,
        };
    }
    if total <= capacity {
        return RowWindow {
            start: 0,
            end: total,
            show_top: false,
            show_bottom: false,
        };
    }

    let cursor = cursor.min(total - 1);
    if capacity == 1 {
        return RowWindow {
            start: cursor,
            end: cursor + 1,
            show_top: false,
            show_bottom: false,
        };
    }
    let edge_capacity = capacity - 1;
    if cursor < edge_capacity {
        return RowWindow {
            start: 0,
            end: edge_capacity,
            show_top: false,
            show_bottom: true,
        };
    }
    if cursor >= total.saturating_sub(edge_capacity) {
        return RowWindow {
            start: total - edge_capacity,
            end: total,
            show_top: true,
            show_bottom: false,
        };
    }
    if capacity == 2 {
        return RowWindow {
            start: cursor,
            end: cursor + 1,
            show_top: true,
            show_bottom: false,
        };
    }

    let content_capacity = capacity - 2;
    let start = cursor + 1 - content_capacity;
    RowWindow {
        start,
        end: start + content_capacity,
        show_top: true,
        show_bottom: true,
    }
}

fn column_window(total: usize, cursor: usize, width: usize) -> ColumnWindow {
    if total == 0 || width < CLIP_CELL_WIDTH {
        return ColumnWindow {
            start: 0,
            end: 0,
            show_left: false,
            show_right: total > 0 && width >= CLAMP_WIDTH,
        };
    }
    let cursor = cursor.min(total - 1);
    let mut best: Option<ColumnWindow> = None;
    for start in 0..=cursor {
        let show_left = start > 0;
        let mut available = width.saturating_sub(usize::from(show_left) * CLAMP_WIDTH);
        let mut count = available / CLIP_CELL_WIDTH;
        if count == 0 {
            continue;
        }
        let mut end = (start + count).min(total);
        let show_right = end < total;
        if show_right {
            available = available.saturating_sub(CLAMP_WIDTH);
            count = available / CLIP_CELL_WIDTH;
            end = (start + count).min(total);
        }
        if end <= cursor {
            continue;
        }
        let candidate = ColumnWindow {
            start,
            end,
            show_left,
            show_right: end < total,
        };
        let candidate_len = candidate.end - candidate.start;
        let replace = best.is_none_or(|current| {
            candidate_len > current.end - current.start
                || (candidate_len == current.end - current.start && candidate.start > current.start)
        });
        if replace {
            best = Some(candidate);
        }
    }
    best.unwrap_or_else(|| {
        let clamp_fits = width >= CLAMP_WIDTH + CLIP_CELL_WIDTH;
        ColumnWindow {
            start: cursor,
            end: cursor + 1,
            show_left: clamp_fits && cursor > 0,
            show_right: clamp_fits && cursor == 0 && total > 1,
        }
    })
}

fn hidden_track_count(rows: &[GridRow]) -> usize {
    rows.iter()
        .filter(|row| matches!(row, GridRow::Track(_)))
        .count()
}

fn clamp_row(
    above: bool,
    hidden_tracks: usize,
    hidden_rows: usize,
    theme: &crate::theme::Theme,
) -> Line<'static> {
    let direction = if above { "↑" } else { "↓" };
    let label = if hidden_tracks > 0 {
        format!(" {direction} +{hidden_tracks} more tracks")
    } else {
        format!(" {direction} +{hidden_rows} more rows")
    };
    Line::from(Span::styled(label, theme.style(Role::ForegroundDim)))
}

fn push_left_clamp(spans: &mut Vec<Span<'static>>, visible: bool, theme: &crate::theme::Theme) {
    if visible {
        spans.push(Span::styled(
            "< more".to_owned(),
            theme.style(Role::ForegroundDim),
        ));
    }
}

fn push_right_clamp(spans: &mut Vec<Span<'static>>, visible: bool, theme: &crate::theme::Theme) {
    if visible {
        spans.push(Span::styled(
            "more >".to_owned(),
            theme.style(Role::ForegroundDim),
        ));
    }
}

fn pick_cell_style(
    theme: &crate::theme::Theme,
    filled: bool,
    playing: bool,
    pending: bool,
) -> Style {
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

fn display_width(s: &str) -> usize {
    Span::raw(s).width()
}

fn display_truncate(s: &str, width: usize) -> String {
    if display_width(s) <= width {
        s.to_owned()
    } else if width == 0 {
        String::new()
    } else {
        let budget = width - display_width("…");
        let mut prefix = String::new();
        let mut best = String::new();
        for grapheme in Span::raw(s).styled_graphemes(Style::default()) {
            prefix.push_str(grapheme.symbol);
            if display_width(&prefix) <= budget {
                best.clone_from(&prefix);
            }
        }
        format!("{best}…")
    }
}

fn display_pad_left(s: &str, width: usize) -> String {
    format!(
        "{}{}",
        " ".repeat(width.saturating_sub(display_width(s))),
        s
    )
}

fn display_pad_right(s: &str, width: usize) -> String {
    format!(
        "{}{}",
        s,
        " ".repeat(width.saturating_sub(display_width(s)))
    )
}

fn display_cell(s: &str, width: usize) -> String {
    let value = display_truncate(s, width);
    format!(" {} ", display_pad_right(&value, width))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::style::Modifier;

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

    #[test]
    fn cursor_follow_keeps_last_track_visible_and_shows_clamp() {
        let backend = TestBackend::new(50, 8);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut session = neume_live::Session::new("scroll");
        session.add_scene("A");
        for i in 0..12 {
            session.add_track(neume_live::Track::midi(
                &format!("track-{i:02}"),
                session.scene_count(),
            ));
        }
        let mut app = App::new();
        app.focus = Focus::Grid;
        app.snapshot.session = Some(Arc::new(session));
        app.improv.cursor_row = 11;

        terminal.draw(|f| draw(f, f.area(), &app)).unwrap();

        let buffer = terminal.backend().buffer();
        let rendered = (0..buffer.area().height)
            .map(|y| {
                (0..buffer.area().width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(rendered.contains("track-11"));
        assert!(rendered.contains("more tracks"));
        assert!(
            buffer.content.iter().any(|cell| {
                cell.symbol() == "·" && cell.modifier.contains(Modifier::REVERSED)
            }),
            "the off-screen cursor track must render a reversed clip cell"
        );
    }

    #[test]
    fn far_right_scene_cursor_stays_visible_with_left_clamp() {
        let backend = TestBackend::new(40, 8);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut session = neume_live::Session::new("scroll");
        for i in 0..10 {
            session.add_scene(&format!("S{i}"));
        }
        session.add_track(neume_live::Track::midi("track", session.scene_count()));
        let mut app = App::new();
        app.focus = Focus::Grid;
        app.snapshot.session = Some(Arc::new(session));
        app.improv.cursor_col = 9;

        terminal.draw(|f| draw(f, f.area(), &app)).unwrap();

        let buffer = terminal.backend().buffer();
        let rendered = (0..buffer.area().height)
            .map(|y| {
                (0..buffer.area().width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(rendered.contains("< more"));
        assert!(rendered.contains("S9"));
        assert!(
            buffer.content.iter().any(|cell| {
                cell.symbol() == "·" && cell.modifier.contains(Modifier::REVERSED)
            }),
            "the far-right cursor scene must render a reversed clip cell"
        );
    }

    #[test]
    fn viewport_helpers_keep_cursor_in_range() {
        for cursor in 0..20 {
            let rows = row_window(20, cursor, 6);
            assert!(rows.start <= cursor && cursor < rows.end);
            let cols = column_window(20, cursor, 30);
            assert!(cols.start <= cursor && cursor < cols.end);
        }
    }

    #[test]
    fn display_helpers_truncate_and_pad_by_terminal_cells() {
        assert_eq!(display_width("界"), 2);
        assert_eq!(display_width("e\u{301}"), 1);
        assert_eq!(display_width(&display_truncate("界界界", 5)), 5);
        assert_eq!(display_width(&display_pad_left("界", 4)), 4);
        assert_eq!(display_width(&display_pad_right("e\u{301}", 3)), 3);
        assert_eq!(display_width(&display_cell("界界", 3)), CLIP_CELL_WIDTH);
    }

    #[test]
    fn display_truncate_preserves_extended_emoji_graphemes() {
        let flag = display_truncate("🇺🇸abc", 3);
        assert_eq!(flag, "🇺🇸…");
        assert_eq!(display_width(&flag), 3);

        let technologist = display_truncate("👩‍💻abc", 3);
        assert_eq!(technologist, "👩‍💻…");
        assert_eq!(display_width(&technologist), 3);
    }

    #[test]
    fn unicode_header_and_track_prefix_align_with_cursor_cell() {
        let backend = TestBackend::new(42, 8);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut session = neume_live::Session::new("unicode");
        session.add_scene("界面");
        session.add_track(neume_live::Track::midi(
            "鼓組みトラック長名",
            session.scene_count(),
        ));
        let mut app = App::new();
        app.focus = Focus::Grid;
        app.snapshot.session = Some(Arc::new(session));

        terminal.draw(|f| draw(f, f.area(), &app)).unwrap();

        let buffer = terminal.backend().buffer();
        let expected_cell_x = 1 + TRACK_PREFIX_WIDTH as u16;
        assert!(
            buffer[(expected_cell_x, 2)]
                .modifier
                .contains(Modifier::REVERSED),
            "clip cell must begin immediately after the 19-cell label/badge prefix"
        );
        assert_eq!(
            buffer[(expected_cell_x + 1, 1)].symbol(),
            "界",
            "scene header must use the same horizontal origin as clip cells"
        );
    }
}
