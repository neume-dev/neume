//! Language-view subsystem for the TUI.
//!
//! Exposes every foreign DSL registered in
//! [`neume_foreign::ForeignLanguage`] as a target view the user can
//! switch the editor pane to via the `Ctrl-Shift-L` keybind. The
//! menu is a vertically-navigable list with `Up`/`Down` cursors,
//! `Enter` to confirm, and `Esc` to cancel.
//!
//! # Active view + canonical AST
//!
//! The editor's source-of-truth is the parsed neume AST. Each view
//! renders the AST through the corresponding foreign-DSL bridge to
//! produce display text in that language; switching back to
//! `Native` returns to the canonical neume source.
//!
//! This module implements the *menu* surface and the active-view
//! state machine; the actual bridge-Lens application against the
//! AST is dispatched by [`crate::app::App`] when the user confirms
//! a view selection.

use neume_foreign::ForeignLanguage;

/// The active editor view. `Native` shows the canonical neume
/// source; every other variant shows the canonical AST rendered
/// through the corresponding foreign-DSL bridge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LanguageView {
    /// Native neume source — the canonical surface.
    Native,
    /// A foreign DSL view by bridge tag.
    Foreign(ForeignLanguage),
}

impl LanguageView {
    /// Human-readable display name for the menu.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Native => "Native (.neu)",
            Self::Foreign(ForeignLanguage::Lilypond) => "Lilypond",
            Self::Foreign(ForeignLanguage::Abc) => "ABC notation",
            Self::Foreign(ForeignLanguage::SuperCollider) => "SuperCollider",
            Self::Foreign(ForeignLanguage::Csound) => "Csound",
            Self::Foreign(ForeignLanguage::TidalMini) => "Tidal mini-notation",
            Self::Foreign(ForeignLanguage::Tidal) => "Tidal Cycles",
        }
    }
}

/// Canonical menu entries: native first, then every registered
/// foreign DSL in `ForeignLanguage::all` order.
#[must_use]
pub fn all_views() -> Vec<LanguageView> {
    let mut out = vec![LanguageView::Native];
    for lang in ForeignLanguage::all() {
        out.push(LanguageView::Foreign(lang));
    }
    out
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
    /// Construct with the cursor on the first entry (Native).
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
            .unwrap_or(LanguageView::Native)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_views_includes_native_plus_every_foreign_language() {
        let views = all_views();
        assert_eq!(views[0], LanguageView::Native);
        // 6 foreign languages registered in ForeignLanguage::all().
        assert_eq!(views.len(), 1 + ForeignLanguage::all().len());
        for lang in ForeignLanguage::all() {
            assert!(views.contains(&LanguageView::Foreign(lang)));
        }
    }

    #[test]
    fn menu_starts_on_native() {
        let m = LanguageMenu::new();
        assert_eq!(m.current(), LanguageView::Native);
    }

    #[test]
    fn move_down_advances_selection() {
        let mut m = LanguageMenu::new();
        m.move_down();
        assert_eq!(m.current(), LanguageView::Foreign(ForeignLanguage::Lilypond));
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
        assert_eq!(m.current(), LanguageView::Native);
    }

    #[test]
    fn labels_are_distinct() {
        let mut labels: Vec<&str> =
            all_views().into_iter().map(LanguageView::label).collect();
        labels.sort_unstable();
        let count = labels.len();
        labels.dedup();
        assert_eq!(labels.len(), count, "every view label must be unique");
    }
}
