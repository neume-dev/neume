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
            .mixer_peaks
            .get(i)
            .copied()
            .unwrap_or((0.0, 0.0));
        let peak = l.max(r);
        let role = peak_role(peak);
        let bar = meter_bar(peak, 8);
        let st_lufs = app
            .snapshot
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
                format!("{:>5.1} dB", db(peak)),
                theme.style(Role::ForegroundDim),
            ),
            Span::raw(" "),
            Span::styled(lufs_text, theme.style(Role::ForegroundDim)),
        ]));
    }
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

fn peak_role(peak: f32) -> Role {
    let db = db(peak);
    if db >= -3.0 {
        Role::MeterHot
    } else if db >= -6.0 {
        Role::MeterWarn
    } else {
        Role::MeterOk
    }
}

fn db(amp: f32) -> f32 {
    if amp <= 1e-6 {
        -60.0
    } else {
        20.0 * amp.log10()
    }
}

fn meter_bar(peak: f32, width: usize) -> String {
    let normalised = peak.clamp(0.0, 1.0);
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
}
