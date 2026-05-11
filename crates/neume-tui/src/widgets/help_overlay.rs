//! Help overlay listing the active keymap.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};

use crate::app::App;
use crate::bridge::snapshot::Mode;
use crate::theme::Role;

/// Render the help overlay centred in `area`.
pub fn draw(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let theme = &app.theme;
    let lines: Vec<Line<'static>> = match app.snapshot.mode {
        Mode::Composition => composition_lines(theme),
        Mode::Improv => improv_lines(theme),
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.style(Role::BorderActive))
        .title(" help (F1 to close) ")
        .title_style(theme.style(Role::Kernel));
    let centred = centre(area, 60, lines.len() as u16 + 2);
    frame.render_widget(Clear, centred);
    frame.render_widget(
        Paragraph::new(lines).block(block).style(theme.style(Role::Help)),
        centred,
    );
}

fn centre(area: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(area.width);
    let h = h.min(area.height);
    let x = area.x + (area.width - w) / 2;
    let y = area.y + (area.height - h) / 2;
    Rect::new(x, y, w, h)
}

fn composition_lines(theme: &crate::theme::Theme) -> Vec<Line<'static>> {
    let key_style = theme.style(Role::Voice);
    let body_style = theme.style(Role::Foreground);
    vec![
        kv(":", "command bar", key_style, body_style),
        kv("Esc", "leave command bar", key_style, body_style),
        kv("F2", "switch to improv", key_style, body_style),
        kv("Ctrl-S", "save (:w)", key_style, body_style),
        kv("Ctrl-R", "reparse + reschedule", key_style, body_style),
        kv("Tab / Shift-Tab", "cycle pane focus", key_style, body_style),
        kv("[ , ]", "bar back / forward", key_style, body_style),
    ]
}

fn improv_lines(theme: &crate::theme::Theme) -> Vec<Line<'static>> {
    let key_style = theme.style(Role::Voice);
    let body_style = theme.style(Role::Foreground);
    vec![
        kv("Space", "play / stop", key_style, body_style),
        kv("Backspace", "rewind", key_style, body_style),
        kv("Enter", "launch clip", key_style, body_style),
        kv("Shift-Enter", "launch scene", key_style, body_style),
        kv("Ctrl-Enter", "stop track", key_style, body_style),
        kv("Arrows", "move grid cursor", key_style, body_style),
        kv("m / s / r", "mute / solo / arm", key_style, body_style),
        kv("[ / ]", "tempo - / +", key_style, body_style),
        kv("+ / -", "volume +/-", key_style, body_style),
        kv(", / .", "pan L / R", key_style, body_style),
        kv("1-9", "direct scene launch", key_style, body_style),
        kv("q", "cycle quantize", key_style, body_style),
        kv("F2", "switch to composition", key_style, body_style),
    ]
}

fn kv(
    key: &'static str,
    body: &'static str,
    key_style: ratatui::style::Style,
    body_style: ratatui::style::Style,
) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!(" {key:<18} "), key_style),
        Span::styled(body, body_style),
    ])
}
