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
    let line = Line::from(vec![
        Span::styled(" neume improv ", theme.style(Role::Voice)),
        Span::styled("│ ", theme.style(Role::ForegroundDim)),
        Span::styled(label, theme.style(Role::Section)),
        Span::raw("  "),
        Span::styled(play_glyph.to_owned(), theme.style(Role::Clock)),
        Span::raw(" "),
        Span::styled(format!("{:.2} BPM", t.bpm), theme.style(Role::Clock)),
        Span::raw("  "),
        Span::styled(
            format!("{}/{}", t.beats_per_bar, t.beat_unit),
            theme.style(Role::Clock),
        ),
        Span::raw("  "),
        Span::styled(format!("bar {bar}.{beat}.{sub:03}"), theme.style(Role::Clock)),
        Span::raw("   "),
        Span::styled("F2 compose", theme.style(Role::ForegroundDim)),
    ]);
    frame.render_widget(Paragraph::new(line), area);
}
