//! End-to-end bidirectional editing across every supported
//! language view.
//!
//! Neume is the hub. Each test scripts the same user flow:
//!
//! 1. Load a neume program with multiple voices.
//! 2. Switch to a foreign view via `Ctrl-Shift-L`.
//! 3. Edit the foreign-view text (replacing a pattern).
//! 4. Switch back to neume.
//! 5. Assert the canonical neume source now contains the edited
//!    pattern under the right voice.
//!
//! The capstone test does the full cross-product: edit propagation
//! from neume through every foreign view and back.

#[path = "e2e_harness.rs"]
mod harness;

use crossterm::event::{KeyCode, KeyModifiers};
use neume_foreign::ForeignLanguage;
use neume_tui::App;
use neume_tui::language_view::{LanguageView, all_views};

use harness::{E2eApp, k, k_mod};

const NEUME_PROGRAM: &str = "@bpm 124\n\
voice kick on drums = \"bd ~ bd ~\"\n\
voice snare on drums = \"~ sn ~ sn\"\n\
voice hat on drums = \"hh hh hh hh\"\n\
voice bass on synth = \"c2 ~ g2 ~\"\n\
section 'A' bars 0..4 voices [kick, snare, hat, bass]\n";

/// Replace the textarea contents with `text` line-by-line, bypassing
/// the keymap so `:`, `#`, and quoted strings land verbatim instead
/// of triggering ex-command mode.
fn set_source(h: &mut E2eApp, text: &str) {
    let lines: Vec<String> = text.lines().map(str::to_owned).collect();
    h.app_mut().source = tui_textarea::TextArea::from(lines);
}

fn source_text(h: &E2eApp) -> String {
    h.app().source.lines().join("\n")
}

/// Drive the Ctrl-Shift-L picker to select `target` from whatever
/// view is currently active. Walks the menu cursor up or down until
/// it lands on the target, then presses Enter.
fn switch_to(h: &mut E2eApp, target: LanguageView) {
    h.press(&k_mod(KeyCode::Char('L'), KeyModifiers::CONTROL));
    assert!(h.app().show_language_view, "picker did not open");
    let entries = all_views();
    let want = entries
        .iter()
        .position(|v| *v == target)
        .expect("target view present in menu");
    while h.app().language_view_menu.selected < want {
        h.press(&k(KeyCode::Down));
    }
    while h.app().language_view_menu.selected > want {
        h.press(&k(KeyCode::Up));
    }
    h.press(&k(KeyCode::Enter));
    assert!(!h.app().show_language_view, "picker did not close");
    assert_eq!(h.app().active_language_view, target);
}

/// Load the canonical neume fixture into a fresh app, bypassing the
/// audio runtime side effects.
fn fresh_with_neume() -> E2eApp {
    let mut h = E2eApp::new(160, 40);
    set_source(&mut h, NEUME_PROGRAM);
    assert_eq!(h.app().active_language_view, LanguageView::Native);
    h
}

// ---------------------------------------------------------------------------
// Per-language: switch to foreign, edit, switch back, observe in neume.
// ---------------------------------------------------------------------------

fn assert_edit_round_trips_through(target: ForeignLanguage, find: &str, replace: &str) {
    let mut h = fresh_with_neume();

    // 1. Switch to the target view; the source pane now shows the
    //    program in the target language.
    switch_to(&mut h, LanguageView::Foreign(target));
    let foreign_text = source_text(&h);
    assert!(
        foreign_text.contains(find),
        "{target:?} view missing `{find}` to edit; rendered:\n{foreign_text}",
    );

    // 2. Edit the foreign-view text.
    let edited = foreign_text.replace(find, replace);
    assert_ne!(edited, foreign_text, "edit did not change the text");
    set_source(&mut h, &edited);

    // 3. Switch back to neume.
    switch_to(&mut h, LanguageView::Native);

    // 4. Observe the edit in canonical neume source: the kick voice
    //    must carry the new pattern, and the untouched voices must
    //    survive.
    let neume_text = source_text(&h);
    assert!(
        neume_text.contains("voice kick on drums = \"bd bd bd bd\""),
        "edit did not propagate to neume after {target:?} round-trip; got:\n{neume_text}",
    );
    assert!(
        neume_text.contains("voice snare on drums = \"~ sn ~ sn\""),
        "snare voice was lost after {target:?} round-trip; got:\n{neume_text}",
    );
}

#[test]
fn edit_through_lilypond_view_round_trips_to_neume() {
    assert_edit_round_trips_through(
        ForeignLanguage::Lilypond,
        "\"bd ~ bd ~\"",
        "\"bd bd bd bd\"",
    );
}

#[test]
fn edit_through_abc_view_round_trips_to_neume() {
    assert_edit_round_trips_through(
        ForeignLanguage::Abc,
        "pattern=\"bd ~ bd ~\"",
        "pattern=\"bd bd bd bd\"",
    );
}

#[test]
fn edit_through_supercollider_view_round_trips_to_neume() {
    assert_edit_round_trips_through(
        ForeignLanguage::SuperCollider,
        "\"bd ~ bd ~\"",
        "\"bd bd bd bd\"",
    );
}

#[test]
fn edit_through_csound_view_round_trips_to_neume() {
    assert_edit_round_trips_through(
        ForeignLanguage::Csound,
        "pattern=\"bd ~ bd ~\"",
        "pattern=\"bd bd bd bd\"",
    );
}

#[test]
fn edit_through_tidal_mini_view_round_trips_to_neume() {
    assert_edit_round_trips_through(
        ForeignLanguage::TidalMini,
        "bd ~ bd ~",
        "bd bd bd bd",
    );
}

#[test]
fn edit_through_tidal_view_round_trips_to_neume() {
    assert_edit_round_trips_through(
        ForeignLanguage::Tidal,
        "s \"bd ~ bd ~\"",
        "s \"bd bd bd bd\"",
    );
}

// ---------------------------------------------------------------------------
// Reverse direction: edit in neume, switch to foreign, observe edit.
// ---------------------------------------------------------------------------

fn assert_neume_edit_propagates_to(target: ForeignLanguage) {
    let mut h = fresh_with_neume();

    // Edit in neume first: change kick's pattern.
    let edited = source_text(&h).replace(
        "voice kick on drums = \"bd ~ bd ~\"",
        "voice kick on drums = \"bd bd bd bd\"",
    );
    set_source(&mut h, &edited);

    // Switch to the target view; the edit should be visible in
    // whatever shape the target encodes patterns.
    switch_to(&mut h, LanguageView::Foreign(target));
    let foreign_text = source_text(&h);
    assert!(
        foreign_text.contains("bd bd bd bd"),
        "neume edit did not surface in {target:?} view; rendered:\n{foreign_text}",
    );
}

#[test]
fn neume_edit_propagates_to_lilypond_view() {
    assert_neume_edit_propagates_to(ForeignLanguage::Lilypond);
}

#[test]
fn neume_edit_propagates_to_abc_view() {
    assert_neume_edit_propagates_to(ForeignLanguage::Abc);
}

#[test]
fn neume_edit_propagates_to_supercollider_view() {
    assert_neume_edit_propagates_to(ForeignLanguage::SuperCollider);
}

#[test]
fn neume_edit_propagates_to_csound_view() {
    assert_neume_edit_propagates_to(ForeignLanguage::Csound);
}

#[test]
fn neume_edit_propagates_to_tidal_mini_view() {
    assert_neume_edit_propagates_to(ForeignLanguage::TidalMini);
}

#[test]
fn neume_edit_propagates_to_tidal_view() {
    assert_neume_edit_propagates_to(ForeignLanguage::Tidal);
}

// ---------------------------------------------------------------------------
// Capstone: the user-described full scenario.
// ---------------------------------------------------------------------------

#[test]
fn full_bidirectional_chain_neume_to_tidal_to_neume_to_lilypond_to_neume_back_to_tidal() {
    let mut h = fresh_with_neume();

    // 1. Start in neume, switch to Tidal.
    switch_to(&mut h, LanguageView::Foreign(ForeignLanguage::Tidal));
    let tidal_one = source_text(&h);
    assert!(
        tidal_one.contains("d_kick = s \"bd ~ bd ~\""),
        "Tidal view missing kick line; got:\n{tidal_one}",
    );

    // 2. Edit in Tidal: change kick's pattern.
    let edited_tidal = tidal_one.replace(
        "d_kick = s \"bd ~ bd ~\"",
        "d_kick = s \"bd bd bd bd\"",
    );
    set_source(&mut h, &edited_tidal);

    // 3. Switch back to neume; verify edit landed.
    switch_to(&mut h, LanguageView::Native);
    let neume_one = source_text(&h);
    assert!(
        neume_one.contains("voice kick on drums = \"bd bd bd bd\""),
        "Tidal edit did not propagate to neume; got:\n{neume_one}",
    );

    // 4. Switch to Lilypond and edit snare's pattern.
    switch_to(&mut h, LanguageView::Foreign(ForeignLanguage::Lilypond));
    let lily = source_text(&h);
    assert!(
        lily.contains("\"~ sn ~ sn\""),
        "Lilypond view missing snare pattern; got:\n{lily}",
    );
    let edited_lily = lily.replace("\"~ sn ~ sn\"", "\"sn sn sn sn\"");
    set_source(&mut h, &edited_lily);

    // 5. Switch back to neume; verify Lilypond edit landed.
    switch_to(&mut h, LanguageView::Native);
    let neume_two = source_text(&h);
    assert!(
        neume_two.contains("voice snare on drums = \"sn sn sn sn\""),
        "Lilypond edit did not propagate to neume; got:\n{neume_two}",
    );
    // Earlier Tidal edit is still there.
    assert!(
        neume_two.contains("voice kick on drums = \"bd bd bd bd\""),
        "earlier Tidal edit was lost; got:\n{neume_two}",
    );

    // 6. Edit in neume directly: change hat's pattern.
    let edited_neume = neume_two.replace(
        "voice hat on drums = \"hh hh hh hh\"",
        "voice hat on drums = \"hh ~ hh ~\"",
    );
    set_source(&mut h, &edited_neume);

    // 7. Switch to Tidal; the neume edit must have propagated.
    switch_to(&mut h, LanguageView::Foreign(ForeignLanguage::Tidal));
    let tidal_two = source_text(&h);
    assert!(
        tidal_two.contains("d_hat = s \"hh ~ hh ~\""),
        "neume edit did not surface in Tidal view; got:\n{tidal_two}",
    );
    // Prior edits to kick + snare also visible.
    assert!(
        tidal_two.contains("d_kick = s \"bd bd bd bd\""),
        "earlier kick edit missing from Tidal view; got:\n{tidal_two}",
    );
    assert!(
        tidal_two.contains("d_snare = s \"sn sn sn sn\""),
        "earlier snare edit missing from Tidal view; got:\n{tidal_two}",
    );
}

#[test]
fn complement_section_survives_every_view_chain() {
    // The neume `section 'A' ...` declaration cannot be expressed in
    // any foreign view; it must round-trip via complement entries.
    let mut h = fresh_with_neume();
    // Walk through every foreign language and return to neume; the
    // section declaration must still be present.
    for lang in ForeignLanguage::all() {
        switch_to(&mut h, LanguageView::Foreign(lang));
    }
    switch_to(&mut h, LanguageView::Native);
    let final_neume = source_text(&h);
    assert!(
        final_neume.contains("section 'A' bars 0..4 voices [kick, snare, hat, bass]"),
        "section declaration lost after full view chain; got:\n{final_neume}",
    );
}

#[test]
fn idempotent_switch_to_same_view_preserves_source_bytewise() {
    let mut h = fresh_with_neume();
    let before = source_text(&h);
    switch_to(&mut h, LanguageView::Native);
    let after = source_text(&h);
    // Active view unchanged -> retranslate_source not called -> bytes identical.
    assert_eq!(after, before);
}

// Force `App` to stay reachable from the harness module.
const _: fn() = || {
    let _ = std::mem::size_of::<App>();
};
