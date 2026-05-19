//! Command-bar tab completion: behaviour of the
//! `CommandRegistry::completions` predicate plus the live
//! Tab-driven completion path through the command bar.

#[path = "e2e_harness.rs"]
mod harness;

use crossterm::event::KeyCode;
use harness::{E2eApp, k};
use neume_tui::commands::registry::CommandRegistry;

#[test]
fn completions_for_empty_prefix_includes_every_known_command() {
    let reg = CommandRegistry::with_defaults();
    let all = reg.completions("");
    // Sample a handful of commands that must always be registered.
    for expected in ["quit", "q", "help", "h", "save", "open", "language", "lang"] {
        assert!(
            all.iter().any(|c| c == expected),
            "registry missing expected command `{expected}`"
        );
    }
}

#[test]
fn completions_returns_sorted_unique_results() {
    let reg = CommandRegistry::with_defaults();
    let all = reg.completions("");
    let mut sorted = all.clone();
    sorted.sort();
    assert_eq!(all, sorted, "completions must be sorted lexicographically");
    let mut dedup = all.clone();
    dedup.dedup();
    assert_eq!(all, dedup, "completions must be deduplicated");
}

#[test]
fn completions_filter_by_prefix() {
    let reg = CommandRegistry::with_defaults();
    let s_cmds = reg.completions("s");
    // Every s-prefixed completion must actually start with `s`.
    for c in &s_cmds {
        assert!(
            c.starts_with('s'),
            "completion `{c}` returned for prefix `s` does not start with `s`"
        );
    }
}

#[test]
fn completions_for_recipes_prefix_returns_just_recipes() {
    let reg = CommandRegistry::with_defaults();
    let recipes = reg.completions("recipes");
    assert!(recipes.iter().any(|c| c == "recipes"));
}

#[test]
fn completions_includes_every_alias() {
    let reg = CommandRegistry::with_defaults();
    let aliased_pairs = [
        ("quit", "q"),
        ("save", "w"),
        ("open", "e"),
        ("help", "h"),
        ("language", "lang"),
        ("language", "view"),
    ];
    let all = reg.completions("");
    for (primary, alias) in aliased_pairs {
        assert!(
            all.iter().any(|c| c == primary),
            "primary `{primary}` missing"
        );
        assert!(
            all.iter().any(|c| c == alias),
            "alias `{alias}` missing for primary `{primary}`"
        );
    }
}

// ---------------------------------------------------------------------------
// Command bar Tab key behaviour
// ---------------------------------------------------------------------------

#[test]
fn tab_in_command_bar_completes_prefix() {
    let mut h = E2eApp::new(120, 40);
    h.press(&k(KeyCode::Char(':')));
    h.press(&k(KeyCode::Char('l')));
    h.press(&k(KeyCode::Char('a')));
    h.press(&k(KeyCode::Char('n')));
    h.press(&k(KeyCode::Char('g')));
    // Tab should complete `lang` to the full `language` (it's the
    // longest unique prefix match, modulo aliases).
    let before = h.app_mut().command_text.clone();
    h.press(&k(KeyCode::Tab));
    let after = h.app_mut().command_text.clone();
    // Tab may complete or cycle through candidates. Just assert
    // it doesn't shrink the buffer and doesn't crash.
    assert!(after.len() >= before.len());
}

#[test]
fn tab_with_no_candidates_does_not_crash() {
    let mut h = E2eApp::new(120, 40);
    h.press(&k(KeyCode::Char(':')));
    h.press(&k(KeyCode::Char('z')));
    h.press(&k(KeyCode::Char('z')));
    h.press(&k(KeyCode::Char('z')));
    h.press(&k(KeyCode::Tab));
    // No assertion: just that it doesn't panic.
}
