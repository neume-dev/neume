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

use neume_core::SourceSpan;
use ratatui::Frame;
use ratatui::layout::{Position, Rect};
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::widgets::{Block, Borders, Paragraph};

use crate::app::{App, Focus};
use crate::highlight;
use crate::highlight_foreign;
use crate::language_view::LanguageView;
use crate::playback_highlight::active_event_spans;
use crate::theme::{Role, Theme};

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

    let mut lines = match app.active_language_view {
        LanguageView::Neume => highlight::highlight_source(app.source.lines(), theme),
        lang => highlight_foreign::highlight_foreign(lang, app.source.lines(), theme),
    };
    overlay_playing_spans(&mut lines, app, theme);
    let cursor = app.source.cursor();
    let cursor_row = cursor.0;
    let cursor_col = cursor.1;

    let line_count = app.source.lines().len();
    let scroll_row = compute_scroll_row(line_count, cursor_row, inner.height as usize);
    let scroll_col = compute_scroll_col(cursor_col, inner.width as usize);

    // No base `.style()`: every Span carries its own foreground, and
    // setting a base would patch over those spans on terminals that
    // resolve `Style::default()` to a concrete reset code.
    let paragraph = Paragraph::new(lines).scroll((scroll_row as u16, scroll_col as u16));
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

/// Paint a "currently playing" background tint on every source
/// region whose byte range overlaps an active event's source span.
///
/// Fine-grained when available: each event firing at the current
/// transport tick contributes a per-token span (e.g. just the
/// `bd` characters within `"bd ~ bd ~"` light up while the
/// matching event is held). When a voice's body is not a linear
/// mini-notation literal, [`active_event_spans`] falls back to the
/// voice-level coarse span, so the whole `voice X on Y = ...`
/// line lights up while any of the voice's events is firing.
///
/// The byte→line resolution below is line-granular (one whole
/// editor line gets the background tint if any of its bytes
/// intersect any active span). The line-level tint keeps the
/// highlighter independent of mid-line span boundaries.
fn overlay_playing_spans(lines: &mut [Line<'static>], app: &App, theme: &Theme) {
    if app.reduced_motion {
        return;
    }
    let Some(schedule) = app.snapshot.schedule.as_ref() else {
        return;
    };
    // Native neume spans refer directly to the displayed buffer.
    // Foreign-view spans use different byte coordinates, so the
    // source pane leaves their playback background unchanged.
    if !matches!(
        app.active_language_view,
        crate::language_view::LanguageView::Neume
    ) {
        return;
    }
    if app.voice_spans.is_empty() && app.voice_event_spans.is_empty() {
        return;
    }
    let tick = app.snapshot.effective_transport_tick();
    let active = active_event_spans(schedule, &app.voice_event_spans, &app.voice_spans, tick);
    if active.is_empty() {
        return;
    }
    // Style for active rows: tint the background to the theme's
    // Playing role. Foreground stays whatever the syntax highlighter
    // assigned per span.
    let Some(playing_bg) = theme.style(Role::Playing).bg else {
        return;
    };
    // Map source-byte ranges to (zero-based) line indices.
    let source = app.source.lines();
    let mut line_starts: Vec<u32> = Vec::with_capacity(source.len() + 1);
    let mut cursor: u32 = 0;
    for line in source {
        line_starts.push(cursor);
        cursor = cursor.saturating_add(line.len() as u32).saturating_add(1); // +1 for newline
    }
    line_starts.push(cursor);

    for (idx, line) in lines.iter_mut().enumerate() {
        let start = line_starts.get(idx).copied().unwrap_or(cursor);
        let end = line_starts.get(idx + 1).copied().unwrap_or(cursor);
        if line_overlaps_any(start, end, &active) {
            for span in &mut line.spans {
                span.style = span.style.bg(playing_bg);
            }
            // If the line was empty (no spans, e.g. trailing blank),
            // skip: there's nothing to paint a background on without
            // adding characters. Skipping keeps the buffer faithful.
            let _ = Style::default();
        }
    }
}

fn line_overlaps_any(line_start: u32, line_end: u32, active: &[SourceSpan]) -> bool {
    active.iter().any(|s| {
        // Half-open intersection: [a,b) ∩ [c,d) non-empty iff a < d and c < b.
        line_start < s.byte_end && s.byte_start < line_end
    })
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

    #[test]
    fn playback_overlay_paints_bg_on_active_voice_line_when_schedule_present() {
        use ratatui::style::{Color, Style};
        use ratatui::text::Span;

        let mut app = App::new();
        let src = "voice kick on drums = \"bd ~ bd ~\"\nvoice snare on drums = \"~ sn ~ sn\"\n";
        let _ = app.load_buffer("test", src);
        // Reparse fills app.voice_spans + app.snapshot.schedule.
        app.reparse().unwrap();
        assert!(
            !app.voice_spans.is_empty(),
            "voice_spans should be populated after reparse"
        );
        assert!(
            app.snapshot.schedule.is_some(),
            "schedule should be populated after reparse"
        );
        // Tick 0: kick's first slot should be firing.
        app.snapshot.request_transport_tick(0);

        // Build lines via the same pipeline as draw.
        let lines_text = app.source.lines();
        let mut lines: Vec<ratatui::text::Line<'static>> = lines_text
            .iter()
            .map(|s| {
                ratatui::text::Line::from(vec![Span::styled(
                    s.clone(),
                    Style::default().fg(Color::White),
                )])
            })
            .collect();
        overlay_playing_spans(&mut lines, &app, &app.theme);

        // The kick line (line 0) should now have at least one span
        // with a background colour set.
        let kick_line = &lines[0];
        let kick_has_bg = kick_line.spans.iter().any(|s| s.style.bg.is_some());
        assert!(
            kick_has_bg,
            "expected the kick voice line to have a playing-bg overlay; spans={:?}",
            kick_line.spans
        );
        // The snare line at tick 0 has only a rest in slot 0, so it
        // should remain without a playing-bg overlay.
        let snare_line = &lines[1];
        let snare_has_bg = snare_line.spans.iter().any(|s| s.style.bg.is_some());
        assert!(
            !snare_has_bg,
            "expected snare voice line to be inactive at tick 0; spans={:?}",
            snare_line.spans
        );
    }

    #[test]
    fn reduced_motion_disables_source_playback_tinting() {
        use ratatui::style::{Color, Style};
        use ratatui::text::Span;

        let mut app = App::new();
        app.load_buffer("test", "voice kick on drums = \"bd ~ bd ~\"\n")
            .unwrap();
        app.reparse().unwrap();
        app.snapshot.request_transport_tick(0);
        app.set_reduced_motion(true);
        let mut lines = app
            .source
            .lines()
            .iter()
            .map(|line| {
                Line::from(Span::styled(
                    line.clone(),
                    Style::default().fg(Color::White),
                ))
            })
            .collect::<Vec<_>>();
        overlay_playing_spans(&mut lines, &app, &app.theme);
        assert!(
            lines
                .iter()
                .flat_map(|line| &line.spans)
                .all(|span| span.style.bg.is_none())
        );
    }
}
