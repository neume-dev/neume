//! Render the Ctrl-Shift-L language-view picker as a centred
//! popup. Selection is single-column, vertically navigable; the
//! highlighted entry tracks `App.language_view_menu.selected`.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, ListState};

use crate::app::App;
use crate::language_view::all_views;
use crate::theme::Role;

/// Render the language-view picker centred over `area`.
pub fn draw(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let theme = &app.theme;
    let centred = centre(area, 48, 12);
    frame.render_widget(Clear, centred);

    let block = Block::default()
        .borders(Borders::ALL)
        .title(Span::styled(
            " Language View — Ctrl-Shift-L ",
            theme.style(Role::BorderActive),
        ));

    let entries = all_views();
    let active = app.active_language_view;
    let items: Vec<ListItem<'_>> = entries
        .iter()
        .map(|view| {
            let marker = if *view == active { " *" } else { "  " };
            let label = crate::language_view::label(*view);
            ListItem::new(Line::from(vec![Span::raw(format!("{marker} {label}"))]))
        })
        .collect();
    let list = List::new(items)
        .block(block)
        .highlight_style(
            theme
                .style(Role::Playing)
                .add_modifier(Modifier::REVERSED),
        )
        .highlight_symbol("> ");
    let mut state = ListState::default();
    state.select(Some(app.language_view_menu.selected));
    frame.render_stateful_widget(list, centred, &mut state);
}

fn centre(area: Rect, width: u16, height: u16) -> Rect {
    let w = width.min(area.width);
    let h = height.min(area.height);
    let x = area.x + (area.width.saturating_sub(w)) / 2;
    let y = area.y + (area.height.saturating_sub(h)) / 2;
    Rect {
        x,
        y,
        width: w,
        height: h,
    }
}
