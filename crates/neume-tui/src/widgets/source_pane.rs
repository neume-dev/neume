//! Source-editor pane backed by `tui-textarea`.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::widgets::{Block, Borders};

use crate::app::{App, Focus};
use crate::theme::Role;

/// Render the source pane.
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
    app.source.set_block(block);
    app.source.set_style(theme.style(Role::Foreground));
    frame.render_widget(&app.source, area);
}
