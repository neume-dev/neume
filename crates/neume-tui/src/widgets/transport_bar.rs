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
    let runtime = &app.snapshot.runtime;
    let grid = &app.snapshot.transport;
    let label = app.label_for_status();
    let (bar, beat, sub) = grid.bars_beats_ticks(app.snapshot.effective_transport_tick());
    let transport_state = if app.snapshot.effective_playing() {
        "PLAYING"
    } else {
        "STOPPED"
    };
    let mut spans = vec![
        Span::styled(" neume improv ", theme.style(Role::Voice)),
        Span::styled("│ ", theme.style(Role::ForegroundDim)),
        Span::styled(label, theme.style(Role::Section)),
        Span::raw("  "),
        Span::styled(transport_state.to_owned(), theme.style(Role::Clock)),
        Span::raw(" "),
        Span::styled(
            format!("{:.2} BPM", app.snapshot.effective_bpm()),
            theme.style(Role::Clock),
        ),
    ];
    if let Some(ramp) = runtime.active_ramp.as_ref() {
        let bars_remaining = (ramp.ticks_remaining as f64)
            / f64::from(grid.ppq.max(1))
            / f64::from(grid.beats_per_bar.max(1));
        spans.push(Span::raw(" "));
        spans.push(Span::styled(
            format!(
                "\u{2192} {:.0} in {:.1} bars",
                ramp.target_bpm, bars_remaining,
            ),
            theme.style(Role::Section),
        ));
    }
    spans.extend([
        Span::raw("  "),
        Span::styled(
            format!("{}/{}", grid.beats_per_bar, grid.beat_unit),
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
    if runtime.audio_cpu_load > 0.0 || runtime.audio_dropouts > 0 {
        let cpu_style = if runtime.audio_cpu_load >= 0.8 {
            theme.style(Role::Error)
        } else {
            theme.style(Role::StatusOk)
        };
        spans.push(Span::raw("  "));
        spans.push(Span::styled(
            format!("cpu {:4.1}%", runtime.audio_cpu_load * 100.0),
            cpu_style,
        ));
        let dropout_style = if runtime.audio_dropouts > 0 {
            theme.style(Role::Error)
        } else {
            theme.style(Role::StatusOk)
        };
        spans.push(Span::raw("  "));
        spans.push(Span::styled(
            format!("dropouts {}", runtime.audio_dropouts),
            dropout_style,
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
    fn transport_state_is_not_glyph_or_color_dependent() {
        let mut app = App::new();
        let stopped = rendered(&app, 120, 1);
        assert!(stopped.contains("STOPPED"));
        app.snapshot.request_playing(true);
        let playing = rendered(&app, 120, 1);
        assert!(playing.contains("PLAYING"));
    }

    #[test]
    fn renders_audio_health() {
        let mut app = App::new();
        let mut runtime = app.snapshot.runtime.clone();
        runtime.audio_cpu_load = 0.825;
        runtime.audio_dropouts = 2;
        app.snapshot.install_runtime(runtime);
        let s = rendered(&app, 180, 1);
        assert!(s.contains("cpu 82.5%"));
        assert!(s.contains("dropouts 2"));
    }

    #[test]
    fn derives_ramp_bars_from_owner_ticks_and_the_ui_grid() {
        let mut app = App::new();
        let runtime = neume_live::RuntimeSnapshot {
            active_ramp: Some(neume_live::ActiveRampSnapshot {
                target_bpm: 140.0,
                ticks_remaining: 3_840,
            }),
            ..app.snapshot.runtime.clone()
        };
        app.snapshot.install_runtime(runtime);

        let four_four = rendered(&app, 180, 1);
        assert!(four_four.contains("140 in 2.0 bars"));
        app.snapshot.transport.beats_per_bar = 3;
        let three_four = rendered(&app, 180, 1);
        assert!(three_four.contains("140 in 2.7 bars"));
    }
}
