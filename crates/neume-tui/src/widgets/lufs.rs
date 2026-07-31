//! Master LUFS / true-peak overlay: momentary, short-term, integrated,
//! and a recent-values histogram.

use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};

use crate::app::App;
use crate::theme::Role;

/// Render the LUFS overlay into `area`.
pub fn draw(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let theme = &app.theme;
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.style(Role::BorderActive))
        .title(" loudness (EBU R128 / BS.1770-4) ")
        .title_style(theme.style(Role::Device));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.area() == 0 {
        return;
    }
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(7), Constraint::Min(1)])
        .split(inner);
    draw_readings(frame, chunks[0], app);
    draw_history(frame, chunks[1], app);
}

fn draw_readings(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let s = &app.snapshot.runtime;
    let lines = vec![
        Line::from(vec![
            Span::styled("momentary  ", Style::default().fg(Color::Gray)),
            Span::styled(
                format!("{:>7.2} LUFS", s.master_lufs_momentary),
                Style::default().fg(color_for_lufs(s.master_lufs_momentary)),
            ),
        ]),
        Line::from(vec![
            Span::styled("short-term ", Style::default().fg(Color::Gray)),
            Span::styled(
                format!("{:>7.2} LUFS", s.master_lufs_short_term),
                Style::default().fg(color_for_lufs(s.master_lufs_short_term)),
            ),
        ]),
        Line::from(vec![
            Span::styled("integrated ", Style::default().fg(Color::Gray)),
            Span::styled(
                format!("{:>7.2} LUFS", s.master_lufs_integrated),
                Style::default().fg(color_for_lufs(s.master_lufs_integrated)),
            ),
        ]),
        Line::from(vec![
            Span::styled("true peak L", Style::default().fg(Color::Gray)),
            Span::styled(
                format!(" {:>7.2} dBTP", s.master_true_peak_l),
                Style::default().fg(color_for_tp(s.master_true_peak_l)),
            ),
        ]),
        Line::from(vec![
            Span::styled("true peak R", Style::default().fg(Color::Gray)),
            Span::styled(
                format!(" {:>7.2} dBTP", s.master_true_peak_r),
                Style::default().fg(color_for_tp(s.master_true_peak_r)),
            ),
        ]),
    ];
    frame.render_widget(Paragraph::new(lines), area);
}

fn draw_history(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let width = area.width as usize;
    let height = area.height as usize;
    if width == 0 || height == 0 {
        return;
    }
    let hist: Vec<f32> = app.snapshot.master_lufs_history.iter().copied().collect();
    if hist.is_empty() {
        let p = Paragraph::new("waiting for audio...").style(Style::default().fg(Color::DarkGray));
        frame.render_widget(p, area);
        return;
    }
    // Map LUFS range [-50..0] to row height.
    let lo = -50.0_f32;
    let hi = 0.0_f32;
    // Take the most recent `width` entries.
    let start = hist.len().saturating_sub(width);
    let window = &hist[start..];
    let mut lines: Vec<Line<'static>> = Vec::with_capacity(height);
    for row in 0..height {
        let row_top = hi - (row as f32) * (hi - lo) / (height as f32);
        let row_bot = row_top - (hi - lo) / (height as f32);
        let mut spans: Vec<Span<'static>> = Vec::with_capacity(width);
        for col in 0..width {
            let v = window.get(col).copied().unwrap_or(neume_dsp::LUFS_FLOOR);
            let cell = if v.is_finite() && v >= row_top {
                '█'
            } else if v.is_finite() && v >= row_bot {
                '▄'
            } else {
                ' '
            };
            spans.push(Span::styled(
                cell.to_string(),
                Style::default().fg(color_for_lufs(v)),
            ));
        }
        lines.push(Line::from(spans));
    }
    frame.render_widget(Paragraph::new(lines), area);
}

fn color_for_lufs(v: f32) -> Color {
    if !v.is_finite() || v < -60.0 {
        return Color::DarkGray;
    }
    if v >= -9.0 {
        Color::LightRed
    } else if v >= -18.0 {
        Color::LightYellow
    } else if v >= -30.0 {
        Color::Green
    } else {
        Color::Cyan
    }
}

fn color_for_tp(v: f32) -> Color {
    if !v.is_finite() || v < -60.0 {
        return Color::DarkGray;
    }
    if v >= -1.0 {
        Color::LightRed
    } else if v >= -3.0 {
        Color::LightYellow
    } else {
        Color::Green
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    #[test]
    fn renders_without_panic_empty() {
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        let app = App::new();
        terminal.draw(|f| draw(f, f.area(), &app)).unwrap();
    }

    #[test]
    fn renders_without_panic_with_history() {
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::new();
        let mut runtime = app.snapshot.runtime.clone();
        runtime.master_lufs_momentary = -14.0;
        runtime.master_lufs_short_term = -16.0;
        runtime.master_lufs_integrated = -23.0;
        runtime.master_true_peak_l = -1.5;
        runtime.master_true_peak_r = -1.4;
        app.snapshot.install_runtime(runtime);
        for i in 0..60 {
            app.snapshot
                .master_lufs_history
                .push_back(-23.0 + ((i as f32) * 0.1).sin() * 5.0);
        }
        terminal.draw(|f| draw(f, f.area(), &app)).unwrap();
    }
}
