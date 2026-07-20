//! Plugin parameter pane.
//!
//! Renders the live parameter list for the focused track's plugin
//! instrument, one parameter per row:
//!
//! ```text
//! Plugin: Surge XT (Surge Synth Team) -- 1683 params
//! cutoff                      0.640 [0.00..1.00] Hz
//! resonance                   0.250 [0.00..1.00]
//! ...
//! ```
//!
//! The pane reads from [`crate::app::App::plugin_params`], which
//! snapshots the audio-thread's plugin host. The cursor row is
//! highlighted; Up/Down keys move it (wired in
//! [`crate::app::App::handle_event`]). Hidden by default; the
//! `Ctrl-P` hotkey toggles visibility.
//!
//! The pane reads the focused track from the improv-mode cursor row;
//! if the focused track has no plugin instrument the pane prints a
//! short hint instead of a parameter table. Below the instrument
//! parameters (or the hint), the pane lists the focused track's
//! pre-fader insert-effect chain declared with `fx <track> : <kind>`,
//! one slot per row with its enabled state.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};

use neume_rt::plugin_host::PluginParam;

use crate::app::App;
use crate::theme::Role;

/// Render the plugin pane over `area`. When the focused track has no
/// plugin instrument, the body shows a short hint instead of a table.
pub fn draw(frame: &mut Frame<'_>, area: Rect, app: &App) {
    if !app.show_plugin_pane {
        return;
    }
    let theme = &app.theme;
    let centred = centre(area, 78, 22);
    frame.render_widget(Clear, centred);
    let track_idx = app.focused_plugin_track();
    let info = app.plugin_info(track_idx);
    let params = app.plugin_params(track_idx);

    let title = match (&info, &params) {
        (Some((name, vendor)), Some(ps)) => {
            format!(
                " Plugin: {name} ({vendor}) -- {} params (Ctrl-P to close) ",
                ps.len()
            )
        }
        _ => " Plugin pane (no instrument on focused track) ".to_owned(),
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.style(Role::Voice))
        .title(title)
        .title_style(theme.style(Role::Voice).add_modifier(Modifier::BOLD));
    let inner = block.inner(centred);
    frame.render_widget(block, centred);

    let body = body_lines(track_idx, params.as_deref(), app, theme);
    frame.render_widget(Paragraph::new(body), inner);
}

fn body_lines(
    track_idx: usize,
    params: Option<&[PluginParam]>,
    app: &App,
    theme: &crate::theme::Theme,
) -> Vec<Line<'static>> {
    let mut lines = match params {
        None => {
            let track_name = app
                .snapshot
                .session
                .as_ref()
                .and_then(|s| s.tracks.get(track_idx).map(|t| t.name.clone()))
                .unwrap_or_else(|| format!("#{track_idx}"));
            vec![
                Line::from(Span::styled(
                    format!("track `{track_name}` has no plugin instrument loaded."),
                    theme.style(Role::ForegroundDim),
                )),
                Line::from(Span::styled(
                    "Hint: declare a `bus ... : vst3 'path' plugin 'Name'` and",
                    theme.style(Role::ForegroundDim),
                )),
                Line::from(Span::styled(
                    "route a `voice` through it via `voice X on <bus>`.",
                    theme.style(Role::ForegroundDim),
                )),
            ]
        }
        Some([]) => vec![Line::from(Span::styled(
            "(plugin exposes no parameters)",
            theme.style(Role::ForegroundDim),
        ))],
        Some(params) => {
            let cursor = app.plugin_pane_cursor.min(params.len() - 1);
            let mut lines = Vec::with_capacity(params.len());
            for (i, p) in params.iter().enumerate() {
                let highlight = i == cursor;
                let row_style = if highlight {
                    theme
                        .style(Role::Foreground)
                        .add_modifier(Modifier::REVERSED)
                } else {
                    theme.style(Role::Foreground)
                };
                lines.push(format_row(p, row_style));
            }
            lines
        }
    };
    lines.extend(insert_effect_lines(track_idx, app, theme));
    lines
}

/// Read-out of the focused track's pre-fader insert-effect chain, one
/// row per slot. Returns an empty vector when the track has no insert
/// effects so the section only appears when there is something to show.
fn insert_effect_lines(
    track_idx: usize,
    app: &App,
    theme: &crate::theme::Theme,
) -> Vec<Line<'static>> {
    let Some(session) = app.snapshot.session.as_ref() else {
        return Vec::new();
    };
    let Some(track) = session.tracks.get(track_idx) else {
        return Vec::new();
    };
    if track.effects.is_empty() {
        return Vec::new();
    }
    let mut lines = Vec::with_capacity(track.effects.len() + 1);
    lines.push(Line::from(Span::styled(
        format!("Insert chain -- {} slot(s)", track.effects.len()),
        theme.style(Role::Voice).add_modifier(Modifier::BOLD),
    )));
    for (i, slot) in track.effects.iter().enumerate() {
        let state = if slot.enabled { "on " } else { "off" };
        let row = format!("{i:>2}. [{state}] {}", truncate(&slot.name, 24));
        let style = if slot.enabled {
            theme.style(Role::Foreground)
        } else {
            theme.style(Role::ForegroundDim)
        };
        lines.push(Line::from(Span::styled(row, style)));
    }
    lines
}

fn format_row(p: &PluginParam, style: Style) -> Line<'static> {
    let name = truncate(&p.name, 24);
    let row = format!(
        "{name:<24} {value:>8.3} [{min:>6.2}..{max:>6.2}]",
        name = name,
        value = p.value,
        min = p.min,
        max = p.max,
    );
    Line::from(Span::styled(row, style))
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_owned()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
        out.push('.');
        out
    }
}

fn centre(area: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(area.width);
    let h = h.min(area.height);
    let x = area.x + (area.width - w) / 2;
    let y = area.y + (area.height - h) / 2;
    Rect::new(x, y, w, h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_rt::plugin_host::PluginParamFlags;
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
    fn renders_nothing_when_pane_hidden() {
        let app = App::new();
        let s = rendered(&app, 100, 24);
        assert!(!s.contains("Plugin:"));
    }

    #[test]
    fn renders_no_instrument_hint_when_track_has_none() {
        let mut app = App::new();
        app.show_plugin_pane = true;
        let s = rendered(&app, 100, 24);
        assert!(
            s.contains("no plugin instrument"),
            "expected no-instrument hint, got:\n{s}"
        );
    }

    #[test]
    fn format_row_emits_name_value_and_range() {
        let p = PluginParam {
            id: 0,
            name: "cutoff".into(),
            min: 0.0,
            max: 1.0,
            default: 0.5,
            value: 0.642,
            flags: PluginParamFlags::default(),
        };
        let line = format_row(&p, Style::default());
        let rendered: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
        assert!(rendered.contains("cutoff"));
        assert!(rendered.contains("0.642"));
        assert!(rendered.contains("0.00"));
        assert!(rendered.contains("1.00"));
    }

    #[test]
    fn truncate_long_names_to_max_width() {
        assert_eq!(truncate("short", 24), "short");
        let long = "very_long_parameter_name_that_overflows";
        let t = truncate(long, 10);
        assert_eq!(t.chars().count(), 10);
        assert!(t.ends_with('.'));
    }
}
