//! Modal overlay listing the recent runtime edit log.
//!
//! The state ([`UndoListState`]) is owned by [`crate::app::App`]; the
//! renderer in this module reads the captured records and paints a
//! scrollable list with cursor support. The modal lists every
//! [`neume_live::EditRecord`] returned by
//! [`neume_live::LiveRuntime::undo_log`], oldest at the top so the
//! user reads the history in chronological order.
//!
//! Selection semantics: "undo to this point" means undo every record
//! between the latest entry and the selected entry (inclusive). The
//! app pops the appropriate number of records by repeatedly invoking
//! [`neume_live::LiveRuntime::undo`].

use ratatui::Frame;
use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, ListState};

use neume_live::EditRecord;

use crate::theme::Theme;

/// Modal state for the `:undo-list` overlay.
#[derive(Debug)]
pub struct UndoListState {
    /// Records captured at modal-open time; oldest at index 0.
    pub records: Vec<EditRecord>,
    /// Cursor row inside `records`. Clamped to `records.len() - 1`
    /// (or `0` when empty).
    pub cursor: usize,
}

impl UndoListState {
    /// Build a fresh modal state from a captured edit log.
    #[must_use]
    pub fn new(records: Vec<EditRecord>) -> Self {
        let cursor = records.len().saturating_sub(1);
        Self { records, cursor }
    }

    /// Move the cursor up one row.
    pub fn cursor_up(&mut self) {
        self.cursor = self.cursor.saturating_sub(1);
    }

    /// Move the cursor down one row.
    pub fn cursor_down(&mut self) {
        if self.records.is_empty() {
            self.cursor = 0;
            return;
        }
        self.cursor = (self.cursor + 1).min(self.records.len() - 1);
    }

    /// Number of records the user wants to undo when they confirm the
    /// modal. Counts only [`EditRecord::Undoable`] entries between the
    /// cursor (exclusive) and the end of the list (inclusive), since
    /// visibility records have no inverse.
    #[must_use]
    pub fn undo_count(&self) -> usize {
        if self.records.is_empty() {
            return 0;
        }
        let start = self.cursor + 1;
        self.records
            .iter()
            .skip(start)
            .filter(|r| r.is_undoable())
            .count()
            // The selected row itself is always undone (when undoable).
            + usize::from(
                self.records
                    .get(self.cursor)
                    .is_some_and(EditRecord::is_undoable),
            )
    }
}

/// Render the modal overlay into `area`. The overlay clears its
/// rectangle before drawing so it sits on top of whatever pane is
/// underneath.
pub fn render(frame: &mut Frame<'_>, area: Rect, state: &UndoListState, theme: &Theme) {
    frame.render_widget(Clear, area);
    let block = Block::default()
        .borders(Borders::ALL)
        .title(Span::styled(
            " edit log ",
            Style::default()
                .fg(theme.palette().fg)
                .add_modifier(Modifier::BOLD),
        ))
        .style(
            Style::default()
                .bg(theme.palette().bg)
                .fg(theme.palette().fg),
        );
    let items: Vec<ListItem<'_>> = state
        .records
        .iter()
        .enumerate()
        .map(|(idx, rec)| record_line(idx, rec, theme))
        .collect();
    let mut list_state = ListState::default();
    list_state.select(Some(
        state.cursor.min(state.records.len().saturating_sub(1)),
    ));
    let list = List::new(items)
        .block(block)
        .highlight_style(
            Style::default()
                .bg(theme.palette().accent_section)
                .fg(theme.palette().bg)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("> ");
    frame.render_stateful_widget(list, area, &mut list_state);
    // Footer hint.
    if area.height >= 3 {
        let footer = Rect {
            x: area.x + 1,
            y: area.y + area.height - 2,
            width: area.width.saturating_sub(2),
            height: 1,
        };
        let hint = format!(
            "Up/Down: select  Enter: undo {} record(s)  Esc: close",
            state.undo_count()
        );
        let line = Line::from(Span::styled(
            hint,
            Style::default().fg(theme.palette().fg_dim),
        ))
        .alignment(Alignment::Right);
        frame.render_widget(line, footer);
    }
}

fn record_line<'a>(idx: usize, rec: &'a EditRecord, theme: &Theme) -> ListItem<'a> {
    let ts = format_timestamp(rec.timestamp_secs());
    let marker = if rec.is_undoable() { "·" } else { "○" };
    let kind_style = if rec.is_undoable() {
        Style::default().fg(theme.palette().fg)
    } else {
        Style::default().fg(theme.palette().fg_dim)
    };
    let text = format!("{idx:>3} {ts} {marker} {}", rec.label());
    ListItem::new(Line::from(Span::styled(text, kind_style)))
}

fn format_timestamp(secs: u64) -> String {
    // Render as `HH:MM:SS` UTC. We avoid pulling in `chrono`; the
    // wall-clock formatting is "good enough" for an edit log.
    let s = secs % 60;
    let m = (secs / 60) % 60;
    let h = (secs / 3600) % 24;
    format!("{h:02}:{m:02}:{s:02}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_live::EditRecord;
    use neume_live::{UndoableCommand, VisibilityCommand};

    fn undoable(label: &str) -> EditRecord {
        EditRecord::Undoable {
            forward: UndoableCommand::ToggleMute { track: 0 },
            inverse: UndoableCommand::ToggleMute { track: 0 },
            label: label.into(),
            timestamp_secs: 0,
        }
    }

    fn visibility(label: &str) -> EditRecord {
        EditRecord::Visibility {
            command: VisibilityCommand::Play,
            label: label.into(),
            timestamp_secs: 0,
        }
    }

    #[test]
    fn cursor_starts_at_last_row() {
        let s = UndoListState::new(vec![undoable("a"), undoable("b"), undoable("c")]);
        assert_eq!(s.cursor, 2);
    }

    #[test]
    fn cursor_clamps_on_navigation() {
        let mut s = UndoListState::new(vec![undoable("a"), undoable("b")]);
        s.cursor_up();
        assert_eq!(s.cursor, 0);
        s.cursor_up();
        assert_eq!(s.cursor, 0);
        s.cursor_down();
        s.cursor_down();
        assert_eq!(s.cursor, 1);
    }

    #[test]
    fn undo_count_skips_visibility_records() {
        let mut s = UndoListState::new(vec![
            undoable("a"),
            visibility("play"),
            undoable("b"),
            visibility("stop"),
            undoable("c"),
        ]);
        // Cursor on the most recent record: undo 1.
        assert_eq!(s.undo_count(), 1);
        // Cursor on the middle undoable: undo b + c == 2.
        s.cursor = 2;
        assert_eq!(s.undo_count(), 2);
        // Cursor on the oldest: undo a + b + c == 3 (visibility skipped).
        s.cursor = 0;
        assert_eq!(s.undo_count(), 3);
    }

    #[test]
    fn empty_state_has_zero_undo_count() {
        let s = UndoListState::new(Vec::new());
        assert_eq!(s.undo_count(), 0);
    }
}
