//! Master spectrum analyser overlay: vertical bar graph with log-frequency
//! x-axis and a -80..0 dBFS y-axis.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};

use crate::app::App;
use crate::theme::Role;

/// Render the master spectrum into `area`.
pub fn draw(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let theme = &app.theme;
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.style(Role::BorderActive))
        .title(" spectrum (master, -80..0 dBFS) ")
        .title_style(theme.style(Role::Device));
    let inner = block.inner(area);
    let Some(spec) = app.snapshot.runtime.master_spectrum.as_ref() else {
        let body = Paragraph::new("waiting for audio...").style(theme.style(Role::ForegroundDim));
        frame.render_widget(body.block(block), area);
        return;
    };
    let width = inner.width.max(1) as usize;
    let height = inner.height.max(1) as usize;
    let columns = log_bin_columns(spec, width);
    let mut lines: Vec<Line<'static>> = Vec::with_capacity(height);
    for row in 0..height {
        // Top row maps to 0 dBFS, bottom row to -80 dBFS.
        let row_db_top = -(row as f32) * (80.0 / height.max(1) as f32);
        let row_db_bot = row_db_top - (80.0 / height.max(1) as f32);
        let mut spans: Vec<Span<'static>> = Vec::with_capacity(width);
        for col in 0..width {
            let db = columns.get(col).copied().unwrap_or(-120.0);
            let cell = if db >= row_db_top {
                '█'
            } else if db >= row_db_bot {
                let frac = ((db - row_db_bot) / (row_db_top - row_db_bot)).clamp(0.0, 1.0);
                if frac > 0.75 {
                    '▇'
                } else if frac > 0.5 {
                    '▆'
                } else if frac > 0.25 {
                    '▄'
                } else {
                    '▂'
                }
            } else {
                ' '
            };
            spans.push(Span::styled(
                cell.to_string(),
                Style::default().fg(color_for_db(db)),
            ));
        }
        lines.push(Line::from(spans));
    }
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

/// Aggregate the linear-frequency bins into `width` log-spaced columns
/// from 20 Hz to Nyquist; each column gets the maximum dB across the
/// linear bins that fall inside it.
fn log_bin_columns(spec: &neume_dsp::SpectrumFrame, width: usize) -> Vec<f32> {
    let nyq = spec.sample_rate * 0.5;
    let low = 20.0_f32.max(spec.bin_hz(1));
    let mut cols = vec![-120.0_f32; width];
    if width == 0 {
        return cols;
    }
    let log_low = low.ln();
    let log_hi = nyq.max(low * 1.5).ln();
    for (k, db) in spec.bins.iter().enumerate().skip(1) {
        let hz = spec.bin_hz(k);
        if hz < low {
            continue;
        }
        let t = ((hz.ln() - log_low) / (log_hi - log_low)).clamp(0.0, 1.0);
        let col = ((t * (width as f32 - 1.0)).round() as usize).min(width - 1);
        if *db > cols[col] {
            cols[col] = *db;
        }
    }
    cols
}

fn color_for_db(db: f32) -> Color {
    if db >= -3.0 {
        Color::LightRed
    } else if db >= -12.0 {
        Color::LightYellow
    } else if db >= -30.0 {
        Color::Green
    } else if db >= -60.0 {
        Color::Cyan
    } else {
        Color::DarkGray
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use std::sync::Arc;

    #[test]
    fn renders_without_panic_no_frame() {
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        let app = App::new();
        terminal.draw(|f| draw(f, f.area(), &app)).unwrap();
    }

    #[test]
    fn renders_without_panic_with_frame() {
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::new();
        let frame = neume_dsp::SpectrumFrame {
            bins: (0..1025).map(|k| -80.0 + (k as f32) * 0.05).collect(),
            sample_rate: 48_000.0,
            fft_size: 2048,
            weighting: neume_dsp::Weighting::Z,
        };
        let mut runtime = app.snapshot.runtime.clone();
        runtime.master_spectrum = Some(Arc::new(frame));
        app.snapshot.install_runtime(runtime);
        terminal.draw(|f| draw(f, f.area(), &app)).unwrap();
    }
}
