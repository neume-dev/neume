//! Language-view subsystem for the TUI.
//!
//! Exposes every DSL registered in [`neume_foreign::Language`]
//! as a target view the user can switch the editor pane to via the
//! `Ctrl-Shift-L` keybind. The menu is a vertically-navigable list
//! with `Up`/`Down` cursors, `Enter` to confirm, and `Esc` to cancel.
//!
//! # Active view + canonical AST
//!
//! The editor's source-of-truth is the parsed neume AST. Each view
//! renders the AST through the corresponding language's bridge to
//! produce display text in that language; selecting `Neume` returns
//! to the canonical neume source. Native neume is just one
//! [`Language`] variant among the others; no special-case
//! `Native` discriminant.

use neume_foreign::Language;

/// The active editor view: a single language from
/// [`Language`]. The TUI uses this directly as the discriminator
/// for `parse_view` / `emit_view`.
pub type LanguageView = Language;

/// Human-readable display label for the menu.
#[must_use]
pub fn label(view: LanguageView) -> &'static str {
    match view {
        LanguageView::Neume => "Native (.neu)",
        LanguageView::Lilypond => "Lilypond",
        LanguageView::Abc => "ABC notation",
        LanguageView::SuperCollider => "SuperCollider",
        LanguageView::Csound => "Csound",
        LanguageView::TidalMini => "Tidal mini-notation",
        LanguageView::Tidal => "Tidal Cycles",
        LanguageView::MusicXml => "MusicXML score",
        LanguageView::Smf => "Standard MIDI File",
        LanguageView::Scl => "Scala tuning (.scl)",
    }
}

/// Canonical menu entries: native (Neume) first, then every other
/// registered language in [`Language::all`] order.
#[must_use]
pub fn all_views() -> Vec<LanguageView> {
    Language::all().to_vec()
}

/// Menu state for the language-view popup.
#[derive(Clone, Debug)]
pub struct LanguageMenu {
    /// Lexicographic position of the selection cursor in the entry
    /// list. Wraps modulo `all_views().len()` under Up/Down.
    pub selected: usize,
}

impl Default for LanguageMenu {
    fn default() -> Self {
        Self::new()
    }
}

impl LanguageMenu {
    /// Construct with the cursor on the first entry (Neume).
    #[must_use]
    pub fn new() -> Self {
        Self { selected: 0 }
    }

    /// Move the cursor down one entry, wrapping at the bottom.
    pub fn move_down(&mut self) {
        let n = all_views().len();
        if n > 0 {
            self.selected = (self.selected + 1) % n;
        }
    }

    /// Move the cursor up one entry, wrapping at the top.
    pub fn move_up(&mut self) {
        let n = all_views().len();
        if n > 0 {
            self.selected = (self.selected + n - 1) % n;
        }
    }

    /// Return the currently-selected view.
    #[must_use]
    pub fn current(&self) -> LanguageView {
        let entries = all_views();
        entries
            .get(self.selected)
            .copied()
            .unwrap_or(LanguageView::Neume)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_views_lists_every_registered_language() {
        let views = all_views();
        assert_eq!(views.len(), Language::all().len());
        for lang in Language::all() {
            assert!(views.contains(&lang));
        }
    }

    #[test]
    fn menu_starts_on_neume() {
        let m = LanguageMenu::new();
        assert_eq!(m.current(), LanguageView::Neume);
    }

    #[test]
    fn move_down_advances_selection() {
        let mut m = LanguageMenu::new();
        m.move_down();
        assert_eq!(m.current(), LanguageView::Lilypond);
    }

    #[test]
    fn move_up_from_top_wraps_to_bottom() {
        let mut m = LanguageMenu::new();
        m.move_up();
        let entries = all_views();
        assert_eq!(m.selected, entries.len() - 1);
    }

    #[test]
    fn move_down_at_bottom_wraps_to_top() {
        let mut m = LanguageMenu::new();
        let n = all_views().len();
        for _ in 0..n {
            m.move_down();
        }
        assert_eq!(m.current(), LanguageView::Neume);
    }

    #[test]
    fn labels_are_distinct() {
        let mut labels: Vec<&str> = all_views().into_iter().map(label).collect();
        labels.sort_unstable();
        let count = labels.len();
        labels.dedup();
        assert_eq!(labels.len(), count, "every view label must be unique");
    }

    #[test]
    fn imported_format_labels_are_truthful() {
        assert_eq!(label(Language::MusicXml), "MusicXML score");
        assert_eq!(label(Language::Smf), "Standard MIDI File");
        assert_eq!(label(Language::Scl), "Scala tuning (.scl)");
    }
}
