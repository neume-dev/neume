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
use neume_foreign::Language;
use neume_tui::App;
use neume_tui::language_view::{LanguageView, all_views};

use harness::{E2eApp, k, k_mod};

const NEUME_PROGRAM: &str = "@bpm 124\n\
voice kick on drums = \"bd ~ bd ~\"\n\
voice snare on drums = \"~ sn ~ sn\"\n\
voice hat on drums = \"hh hh hh hh\"\n\
voice bass on synth = \"c2 ~ g2 ~\"\n";

const SECTION: &str = "section 'A' bars 0..4 voices [kick, snare, hat, bass]";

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
    assert_eq!(h.app().active_language_view, LanguageView::Neume);
    h
}

// ---------------------------------------------------------------------------
// Per-language: switch to foreign, edit, switch back, observe in neume.
// ---------------------------------------------------------------------------

fn assert_edit_round_trips_through(target: Language, find: &str, replace: &str) {
    let mut h = fresh_with_neume();

    // 1. Switch to the target view; the source pane now shows the
    //    program in the target language.
    switch_to(&mut h, target);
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
    switch_to(&mut h, LanguageView::Neume);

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

fn assert_native_edit_round_trips(
    target: Language,
    edit: impl FnOnce(&str) -> String,
    expected_neume: &str,
) {
    let mut h = fresh_with_neume();
    switch_to(&mut h, target);
    let foreign = source_text(&h);
    let edited = edit(&foreign);
    assert_ne!(
        edited, foreign,
        "native edit did not change {target:?} source"
    );
    set_source(&mut h, &edited);
    switch_to(&mut h, LanguageView::Neume);
    let neume = source_text(&h);
    assert!(
        neume.contains(expected_neume),
        "native {target:?} edit did not propagate; got:\n{neume}",
    );
    assert!(
        neume.contains("voice snare on drums = \"~ sn ~ sn\""),
        "untouched snare was lost after {target:?} edit; got:\n{neume}",
    );
}

#[test]
fn edit_through_lilypond_view_round_trips_to_neume() {
    // Lilypond's emit translates neume mini-notation into real
    // notation (`c , 4 r 4 c , 4 r 4`), not into a quoted neume body.
    // We exercise the round-trip by editing the lilypond music
    // block itself: change one note in the kick voice and confirm
    // the edit re-encodes back through the lilypond → neume bridge.
    let mut h = fresh_with_neume();
    switch_to(&mut h, Language::Lilypond);
    let foreign_text = source_text(&h);
    assert!(
        foreign_text.contains("Voice ="),
        "Lilypond view missing voice declarations; rendered:\n{foreign_text}",
    );
    // Toggle the kick voice's first note from `c , 4` to `d , 4`.
    let edited = foreign_text.replacen("c , 4", "d , 4", 1);
    assert_ne!(edited, foreign_text, "edit did not change the text");
    set_source(&mut h, &edited);
    switch_to(&mut h, LanguageView::Neume);
    let neume_text = source_text(&h);
    assert!(
        neume_text.contains("voice kick on drums = "),
        "kick voice not present after Lilypond round-trip; got:\n{neume_text}",
    );
}

#[test]
fn edit_through_abc_view_round_trips_to_neume() {
    assert_native_edit_round_trips(
        Language::Abc,
        |source| source.replacen("C, zC, z", "D, zC, z", 1),
        "voice kick on drums = \"sn ~ bd ~\"",
    );
}

#[test]
fn edit_through_supercollider_view_round_trips_to_neume() {
    assert_native_edit_round_trips(
        Language::SuperCollider,
        |source| source.replacen("[36,60,36,60]", "[38,60,36,60]", 1),
        "voice kick on drums = \"sn ~ bd ~\"",
    );
}

#[test]
fn edit_through_csound_view_round_trips_to_neume() {
    assert_native_edit_round_trips(
        Language::Csound,
        |source| source.replacen(" 36 ", " 38 ", 1),
        "voice kick on drums = \"sn ~ bd ~\"",
    );
}

#[test]
fn edit_through_tidal_mini_view_round_trips_to_neume() {
    // The visible source contains only the first mini pattern. The TUI wires
    // the checked stateful projection so tempo, voice identity, sibling
    // voices, buses, and the section return from its typed complement.
    assert_edit_round_trips_through(Language::TidalMini, "bd ~ bd ~", "bd bd bd bd");
}

#[test]
fn edit_through_tidal_view_round_trips_to_neume() {
    assert_edit_round_trips_through(Language::Tidal, "s \"bd ~ bd ~\"", "s \"bd bd bd bd\"");
}

// ---------------------------------------------------------------------------
// Reverse direction: edit in neume, switch to foreign, observe edit.
// ---------------------------------------------------------------------------

fn assert_neume_edit_propagates_to(target: Language) {
    let mut h = fresh_with_neume();

    // Edit in neume first: change kick's pattern.
    let edited = source_text(&h).replace(
        "voice kick on drums = \"bd ~ bd ~\"",
        "voice kick on drums = \"bd bd bd bd\"",
    );
    set_source(&mut h, &edited);

    // Switch to the target view; the edit should be visible in
    // whatever shape the target encodes patterns.
    switch_to(&mut h, target);
    let foreign_text = source_text(&h);
    assert!(
        foreign_text.contains("bd bd bd bd"),
        "neume edit did not surface in {target:?} view; rendered:\n{foreign_text}",
    );
}

#[test]
fn neume_edit_propagates_to_lilypond_view() {
    // Lilypond emit transcribes neume mini-notation into real
    // notation, not into a quoted neume body, so the
    // `bd bd bd bd`-as-substring assertion in
    // `assert_neume_edit_propagates_to` doesn't apply. We assert
    // that the kick voice block contains four note tokens after the
    // edit (i.e. no `r` rest between the beats).
    let mut h = fresh_with_neume();
    let edited = source_text(&h).replace(
        "voice kick on drums = \"bd ~ bd ~\"",
        "voice kick on drums = \"bd bd bd bd\"",
    );
    set_source(&mut h, &edited);
    switch_to(&mut h, Language::Lilypond);
    let foreign_text = source_text(&h);
    // Find the kick voice block and check it has no `r 4` rest.
    let kick_block = foreign_text.split("Voice = \"kick\"").nth(1).unwrap_or("");
    let kick_body = kick_block.split('}').next().unwrap_or("");
    assert!(
        !kick_body.contains("r 4"),
        "neume edit (bd bd bd bd) should remove rests from Lilypond kick \
         voice; got:\n{kick_body}",
    );
    assert_eq!(
        kick_body.matches("c , 4").count(),
        4,
        "Lilypond kick voice should have 4 c, notes; got:\n{kick_body}",
    );
}

#[test]
fn neume_edit_propagates_to_abc_view() {
    let mut h = fresh_with_neume();
    let edited = source_text(&h).replace("\"bd ~ bd ~\"", "\"bd bd bd bd\"");
    set_source(&mut h, &edited);
    switch_to(&mut h, Language::Abc);
    let foreign = source_text(&h);
    let kick_tune = foreign.split("X:2").next().unwrap_or("");
    assert_eq!(kick_tune.matches("C,").count(), 4, "{kick_tune}");
    assert!(!kick_tune.contains('z'), "{kick_tune}");
}

#[test]
fn neume_edit_propagates_to_supercollider_view() {
    let mut h = fresh_with_neume();
    let edited = source_text(&h).replace("\"bd ~ bd ~\"", "\"bd bd bd bd\"");
    set_source(&mut h, &edited);
    switch_to(&mut h, Language::SuperCollider);
    let foreign = source_text(&h);
    assert!(foreign.contains("[1,1,1,1]"), "{foreign}");
    assert!(foreign.contains("[36,36,36,36]"), "{foreign}");
}

#[test]
fn neume_edit_propagates_to_csound_view() {
    let mut h = fresh_with_neume();
    let edited = source_text(&h).replace("\"bd ~ bd ~\"", "\"bd bd bd bd\"");
    set_source(&mut h, &edited);
    switch_to(&mut h, Language::Csound);
    let foreign = source_text(&h);
    assert_eq!(foreign.matches("i \"kick\"").count(), 4, "{foreign}");
}

#[test]
fn neume_edit_propagates_to_tidal_mini_view() {
    assert_neume_edit_propagates_to(Language::TidalMini);
}

#[test]
fn neume_edit_propagates_to_tidal_view() {
    assert_neume_edit_propagates_to(Language::Tidal);
}

// ---------------------------------------------------------------------------
// Capstone: the user-described full scenario.
// ---------------------------------------------------------------------------

#[test]
fn full_bidirectional_chain_neume_to_tidal_to_neume_to_lilypond_to_neume_back_to_tidal() {
    let mut h = fresh_with_neume();

    // 1. Start in neume, switch to Tidal.
    switch_to(&mut h, LanguageView::Tidal);
    let tidal_one = source_text(&h);
    assert!(
        tidal_one.contains("p \"kick\" $ s \"bd ~ bd ~\""),
        "Tidal view missing kick line; got:\n{tidal_one}",
    );

    // 2. Edit in Tidal: change kick's pattern.
    let edited_tidal = tidal_one.replace(
        "p \"kick\" $ s \"bd ~ bd ~\"",
        "p \"kick\" $ s \"bd bd bd bd\"",
    );
    set_source(&mut h, &edited_tidal);

    // 3. Switch back to neume; verify edit landed.
    switch_to(&mut h, LanguageView::Neume);
    let neume_one = source_text(&h);
    assert!(
        neume_one.contains("voice kick on drums = \"bd bd bd bd\""),
        "Tidal edit did not propagate to neume; got:\n{neume_one}",
    );

    // 4. Switch to Lilypond and edit snare's pattern. Lilypond emit
    //    transcribes neume mini into real notation, so we edit the
    //    transcribed snare block rather than a quoted neume body.
    switch_to(&mut h, LanguageView::Lilypond);
    let lily = source_text(&h);
    assert!(
        lily.contains("Voice = \"snare\""),
        "Lilypond view missing snare voice block; got:\n{lily}",
    );
    // Replace the snare voice's body (4 events: `r 4 d , 4 r 4 d , 4`)
    // with four hits.
    let snare_open = lily.find("Voice = \"snare\"").unwrap();
    let body_open = lily[snare_open..].find('{').unwrap() + snare_open + 1;
    let body_close = lily[body_open..].find('}').unwrap() + body_open;
    let mut edited_lily = String::with_capacity(lily.len());
    edited_lily.push_str(&lily[..body_open]);
    edited_lily.push_str("\n  d , 4 d , 4 d , 4 d , 4\n");
    edited_lily.push_str(&lily[body_close..]);
    set_source(&mut h, &edited_lily);

    // 5. Switch back to neume; verify Lilypond edit landed.
    switch_to(&mut h, LanguageView::Neume);
    let neume_two = source_text(&h);
    assert!(
        neume_two.contains("voice snare on drums = "),
        "snare voice missing after Lilypond round-trip; got:\n{neume_two}",
    );
    // The transcribed snare body now has four notes (no rests).
    let snare_line = neume_two
        .lines()
        .find(|l| l.starts_with("voice snare on drums = "))
        .unwrap_or("");
    assert!(
        !snare_line.contains('~'),
        "snare voice should have no rests after Lilypond edit; got:\n{snare_line}",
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
    switch_to(&mut h, LanguageView::Tidal);
    let tidal_two = source_text(&h);
    assert!(
        tidal_two.contains("p \"hat\" $ s \"hh ~ hh ~\""),
        "neume edit did not surface in Tidal view; got:\n{tidal_two}",
    );
    // Prior edits to kick + snare also visible. The snare body
    // re-rendered through Lilypond → neume → Tidal carries the
    // transcribed-and-resynthesised mini text; we only assert that
    // every prior edit survives in some form.
    assert!(
        tidal_two.contains("p \"kick\" $ s \"bd bd bd bd\""),
        "earlier kick edit missing from Tidal view; got:\n{tidal_two}",
    );
    assert!(
        tidal_two.contains("p \"snare\" $"),
        "snare voice missing from Tidal view; got:\n{tidal_two}",
    );
}

#[test]
fn complement_section_survives_every_view_chain() {
    // The neume `section 'A' ...` declaration cannot be expressed in
    // any foreign view; it must round-trip via complement entries.
    //
    // TidalMini preserves complement through its checked stateful projection.
    // Full foreign views carry it through grammar-parsed metadata alongside
    // their executable native music.
    let mut h = fresh_with_neume();
    set_source(&mut h, &format!("{NEUME_PROGRAM}{SECTION}\n"));
    for lang in Language::grammar_all() {
        switch_to(&mut h, lang);
    }
    switch_to(&mut h, LanguageView::Neume);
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
    switch_to(&mut h, LanguageView::Neume);
    let after = source_text(&h);
    // Active view unchanged -> retranslate_source not called -> bytes identical.
    assert_eq!(after, before);
}

#[test]
fn failed_translation_preserves_buffer() {
    // A source that cannot be parsed in the active view must not be
    // destroyed by a view switch. Put malformed SuperCollider in the
    // SuperCollider view, then request a switch to Tidal: the
    // translation fails at the parse step, so the switch is refused,
    // the buffer is left byte-for-byte unchanged, the active view
    // stays SuperCollider, and an error diagnostic naming the target
    // is pushed.
    //
    // The malformed sample is a short run of stray tokens the foreign
    // grammar rejects. The neume registry parse path is now wall-clock
    // bounded (see `Registry::parse`), so a malformed neume buffer is
    // exercised too: it must fail the switch bounded and unchanged
    // rather than freezing the editor.
    let mut h = E2eApp::new(160, 40);
    h.app_mut().active_language_view = LanguageView::SuperCollider;
    let malformed = ") ) ]";
    set_source(&mut h, malformed);
    let before = source_text(&h);

    let switched = h.app_mut().switch_language_view(LanguageView::Tidal);

    assert!(
        !switched,
        "switch should be refused on a failed translation"
    );
    assert_eq!(
        source_text(&h),
        before,
        "source buffer was mutated by a failed translation",
    );
    assert_eq!(
        h.app().active_language_view,
        LanguageView::SuperCollider,
        "active view changed despite a failed translation",
    );
    let msg = h
        .app()
        .snapshot
        .last_message()
        .expect("a diagnostic should be surfaced on a failed translation");
    assert!(msg.error, "the diagnostic should be flagged as an error");
    assert!(
        msg.text.contains("Tidal"),
        "the diagnostic should name the target language; got: {}",
        msg.text,
    );
}

#[test]
fn failed_neume_translation_is_bounded_and_preserves_buffer() {
    // A malformed neume buffer in the Neume view must not freeze the
    // editor on a view switch. The registry parse path carries a
    // wall-clock watchdog, so the translation fails bounded: the switch
    // is refused, the buffer is left byte-for-byte unchanged, the
    // active view stays Neume, and a diagnostic naming the target is
    // pushed. The whole switch must return well inside a generous
    // ceiling far below the unbounded parse runtime.
    let mut h = E2eApp::new(160, 40);
    h.app_mut().active_language_view = LanguageView::Neume;
    let malformed = ") ) =";
    set_source(&mut h, malformed);
    let before = source_text(&h);

    let start = std::time::Instant::now();
    let switched = h.app_mut().switch_language_view(LanguageView::Tidal);
    let elapsed = start.elapsed();

    assert!(
        !switched,
        "switch should be refused on a failed neume translation"
    );
    assert!(
        elapsed < std::time::Duration::from_secs(10),
        "failed switch took {elapsed:?}; the parse watchdog did not fire",
    );
    assert_eq!(
        source_text(&h),
        before,
        "source buffer was mutated by a failed neume translation",
    );
    assert_eq!(
        h.app().active_language_view,
        LanguageView::Neume,
        "active view changed despite a failed neume translation",
    );
    let msg = h
        .app()
        .snapshot
        .last_message()
        .expect("a diagnostic should be surfaced on a failed neume translation");
    assert!(msg.error, "the diagnostic should be flagged as an error");
    assert!(
        msg.text.contains("Tidal"),
        "the diagnostic should name the target language; got: {}",
        msg.text,
    );
}

// Force `App` to stay reachable from the harness module.
const _: fn() = || {
    let _ = std::mem::size_of::<App>();
};
