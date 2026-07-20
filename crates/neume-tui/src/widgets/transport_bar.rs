//! Improv-mode transport bar: tempo, meter, bars.beats.ticks, mode toggle.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::app::App;
use crate::theme::Role;

/// Render the transport bar.
pub fn draw(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let theme = &app.theme;
    let t = &app.snapshot.transport;
    let label = app.label_for_status();
    let (bar, beat, sub) = t.bars_beats_ticks();
    let play_glyph = if t.playing { "▶" } else { "■" };
    let mut spans = vec![
        Span::styled(" neume improv ", theme.style(Role::Voice)),
        Span::styled("│ ", theme.style(Role::ForegroundDim)),
        Span::styled(label, theme.style(Role::Section)),
        Span::raw("  "),
        Span::styled(play_glyph.to_owned(), theme.style(Role::Clock)),
        Span::raw(" "),
        Span::styled(format!("{:.2} BPM", t.bpm), theme.style(Role::Clock)),
    ];
    if let Some(ramp) = t.active_ramp.as_ref() {
        spans.push(Span::raw(" "));
        spans.push(Span::styled(
            format!(
                "\u{2192} {:.0} in {:.1} bars",
                ramp.target_bpm, ramp.bars_remaining,
            ),
            theme.style(Role::Section),
        ));
    }
    spans.extend([
        Span::raw("  "),
        Span::styled(
            format!("{}/{}", t.beats_per_bar, t.beat_unit),
            theme.style(Role::Clock),
        ),
        Span::raw("  "),
        Span::styled(
            format!("bar {bar}.{beat}.{sub:03}"),
            theme.style(Role::Clock),
        ),
        Span::raw("  "),
        Span::styled(
            format!("q:{}", quantize_label(app.improv.quantize)),
            theme.style(Role::Section),
        ),
    ]);
    if app.snapshot.count_in_bars > 0 {
        spans.push(Span::raw("  "));
        spans.push(Span::styled(
            format!("count-in {}", app.snapshot.count_in_bars),
            theme.style(Role::Pending),
        ));
    }
    spans.extend([
        Span::raw("   "),
        Span::styled("F2 compose", theme.style(Role::ForegroundDim)),
    ]);
    let line = Line::from(spans);
    frame.render_widget(Paragraph::new(line), area);
}

/// Short transport-bar label for the active launch quantization.
fn quantize_label(q: neume_live::LaunchQuantize) -> &'static str {
    use neume_live::LaunchQuantize;
    match q {
        LaunchQuantize::None => "off",
        LaunchQuantize::Sixteenth => "1/16",
        LaunchQuantize::Beat => "beat",
        LaunchQuantize::HalfBar => "1/2bar",
        LaunchQuantize::Bar => "1bar",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    fn rendered(app: &App, w: u16, h: u16) -> String {
        let backend = TestBackend::new(w, h);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|f| draw(f, f.area(), app)).unwrap();
        let buf = terminal.backend().buffer();
        let mut out = String::new();
        for y in 0..buf.area().height {
            for x in 0..buf.area().width {
                out.push_str(buf[(x, y)].symbol());
            }
            out.push('\n');
        }
        out
    }

    #[test]
    fn renders_without_panic() {
        let app = App::new();
        let s = rendered(&app, 120, 1);
        assert!(s.contains("neume improv"));
        assert!(s.contains("BPM"));
        assert!(s.contains("bar"));
    }

    #[test]
    fn play_glyph_flips_with_transport() {
        let mut app = App::new();
        let stopped = rendered(&app, 120, 1);
        assert!(stopped.contains("\u{25A0}"));
        app.snapshot.transport.playing = true;
        let playing = rendered(&app, 120, 1);
        assert!(playing.contains("\u{25B6}"));
    }
}
