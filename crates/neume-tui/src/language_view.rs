//! Language-view subsystem for the TUI.
//!
//! Exposes every DSL registered in [`neume_foreign::Language`]
//! as a target view the user can switch the editor pane to via the
//! `Ctrl-Shift-L` keybind. The menu is a vertically-navigable list
//! with `Up`/`Down` cursors, `Enter` to confirm, and `Esc` to cancel.
//!
//! # Active view and semantic route
//!
//! The menu entries are restricted to targets that the active document can
//! reach through a typed semantic route. Native Neume remains one concrete
//! language in the route graph.

use neume_foreign::Language;
use neume_foreign::routes::{RouteCapability, RouteDescriptor};

/// The active editor view: a single language from
/// [`Language`].
pub type LanguageView = Language;

/// One explicitly selectable semantic route and target language.
pub type LanguageRoute = RouteDescriptor;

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

/// Human-readable label for an explicit semantic route.
#[must_use]
pub fn route_label(route: LanguageRoute) -> String {
    format!("{} ({})", label(route.target), route.capability.name())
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
    /// Text routes valid for the current document.
    pub entries: Vec<LanguageRoute>,
}

impl Default for LanguageMenu {
    fn default() -> Self {
        Self::new()
    }
}

impl LanguageMenu {
    /// Construct with a placeholder native score route.
    #[must_use]
    pub fn new() -> Self {
        Self {
            selected: 0,
            entries: vec![LanguageRoute {
                capability: RouteCapability::Score,
                target: Language::Neume,
            }],
        }
    }

    /// Construct a menu from current-document route discovery.
    #[must_use]
    pub fn for_entries(
        entries: Vec<LanguageRoute>,
        active: LanguageView,
        active_capability: Option<RouteCapability>,
    ) -> Self {
        let selected = entries
            .iter()
            .position(|route| route.target == active && active_capability == Some(route.capability))
            .or_else(|| entries.iter().position(|route| route.target == active))
            .unwrap_or(0);
        Self { selected, entries }
    }

    /// Move the cursor down one entry, wrapping at the bottom.
    pub fn move_down(&mut self) {
        let n = self.entries.len();
        if n > 0 {
            self.selected = (self.selected + 1) % n;
        }
    }

    /// Move the cursor up one entry, wrapping at the top.
    pub fn move_up(&mut self) {
        let n = self.entries.len();
        if n > 0 {
            self.selected = (self.selected + n - 1) % n;
        }
    }

    /// Return the currently-selected view.
    #[must_use]
    pub fn current(&self) -> Option<LanguageRoute> {
        self.entries.get(self.selected).copied()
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
        assert_eq!(m.current().expect("entry").target, LanguageView::Neume);
    }

    #[test]
    fn move_down_advances_selection() {
        let mut m = LanguageMenu::for_entries(
            vec![
                LanguageRoute {
                    capability: RouteCapability::Score,
                    target: Language::Neume,
                },
                LanguageRoute {
                    capability: RouteCapability::Pattern,
                    target: Language::Tidal,
                },
            ],
            Language::Neume,
            Some(RouteCapability::Score),
        );
        m.move_down();
        assert_eq!(m.current().expect("entry").target, LanguageView::Tidal);
    }

    #[test]
    fn move_up_from_top_wraps_to_bottom() {
        let mut m = LanguageMenu::new();
        m.move_up();
        assert_eq!(m.selected, m.entries.len() - 1);
    }

    #[test]
    fn move_down_at_bottom_wraps_to_top() {
        let mut m = LanguageMenu::new();
        let n = m.entries.len();
        for _ in 0..n {
            m.move_down();
        }
        assert_eq!(m.current().expect("entry").target, LanguageView::Neume);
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
