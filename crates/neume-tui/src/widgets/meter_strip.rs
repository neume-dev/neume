//! Per-track stereo peak meter strip.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};

use crate::app::{App, Focus};
use crate::theme::Role;

/// Render the meter strip.
pub fn draw(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let theme = &app.theme;
    let focused = matches!(app.focus, Focus::Mixer);
    let border_style = if focused {
        theme.style(Role::BorderActive)
    } else {
        theme.style(Role::BorderInactive)
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border_style)
        .title(" meters ")
        .title_style(theme.style(Role::Device));
    let Some(session) = app.snapshot.session.as_ref() else {
        frame.render_widget(Paragraph::new(""), area);
        return;
    };
    let mut lines: Vec<Line<'static>> = Vec::new();
    for (i, track) in session.tracks.iter().enumerate() {
        let (l, r) = app
            .snapshot
            .runtime
            .track_true_peak
            .get(i)
            .copied()
            .unwrap_or((f32::NEG_INFINITY, f32::NEG_INFINITY));
        let peak_dbtp = l.max(r);
        let role = peak_role(peak_dbtp);
        let bar = meter_bar(peak_dbtp, 8);
        let st_lufs = app
            .snapshot
            .runtime
            .track_lufs_short_term
            .get(i)
            .copied()
            .unwrap_or(f32::NEG_INFINITY);
        let lufs_text = if st_lufs.is_finite() && st_lufs > -100.0 {
            format!("{st_lufs:>5.1} LU")
        } else {
            "  -- LU".to_owned()
        };
        lines.push(Line::from(vec![
            Span::styled(
                format!(" {:<10} ", short(&track.name, 10)),
                theme.style(Role::Voice),
            ),
            Span::styled(bar, theme.style(role)),
            Span::raw(" "),
            Span::styled(
                format!("{:>5.1} dBTP", display_dbtp(peak_dbtp)),
                theme.style(Role::ForegroundDim),
            ),
            Span::raw(" "),
            Span::styled(lufs_text, theme.style(Role::ForegroundDim)),
        ]));
    }
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

fn peak_role(dbtp: f32) -> Role {
    if dbtp >= -3.0 {
        Role::MeterHot
    } else if dbtp >= -6.0 {
        Role::MeterWarn
    } else {
        Role::MeterOk
    }
}

fn display_dbtp(dbtp: f32) -> f32 {
    if dbtp == f32::INFINITY {
        0.0
    } else if dbtp.is_finite() {
        dbtp
    } else {
        -60.0
    }
}

fn meter_bar(dbtp: f32, width: usize) -> String {
    const FLOOR_DBTP: f32 = -60.0;
    const CEILING_DBTP: f32 = 0.0;
    let dbtp = display_dbtp(dbtp).clamp(FLOOR_DBTP, CEILING_DBTP);
    let normalised = (dbtp - FLOOR_DBTP) / (CEILING_DBTP - FLOOR_DBTP);
    let fill = (normalised * width as f32).round() as usize;
    let fill = fill.min(width);
    let mut s = String::with_capacity(width);
    for _ in 0..fill {
        s.push('▓');
    }
    for _ in fill..width {
        s.push('░');
    }
    s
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

    #[test]
    fn positive_infinite_peak_renders_as_overload_not_silence() {
        assert_eq!(meter_bar(f32::INFINITY, 8), "▓▓▓▓▓▓▓▓");
        assert_eq!(peak_role(display_dbtp(f32::INFINITY)), Role::MeterHot);
        assert_eq!(meter_bar(f32::NEG_INFINITY, 8), "░░░░░░░░");
    }
}
