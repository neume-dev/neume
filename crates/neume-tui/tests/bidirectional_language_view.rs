//! End-to-end tests for capability-indexed language routes in the editor.

#[path = "e2e_harness.rs"]
mod harness;

use neume_foreign::Language;
use neume_foreign::routes::{RouteCapability, RouteDescriptor};
use neume_tui::language_view::LanguageRoute;

use harness::E2eApp;

const PATTERNS: &str = "@bpm 124\n\
voice kick on drums = \"bd ~ bd ~\"\n\
voice snare on drums = \"~ sn ~ sn\"\n";

fn route(capability: RouteCapability, target: Language) -> LanguageRoute {
    RouteDescriptor { capability, target }
}

fn set_source(harness: &mut E2eApp, source: &str) {
    harness.app_mut().source =
        tui_textarea::TextArea::from(source.lines().map(str::to_owned).collect::<Vec<_>>());
}

fn source(harness: &E2eApp) -> String {
    harness.app().source.lines().join("\n")
}

fn patterns() -> E2eApp {
    let mut harness = E2eApp::new(160, 40);
    set_source(&mut harness, PATTERNS);
    harness
}

#[test]
fn picker_exposes_explicit_text_routes_and_omits_binary_smf() {
    let mut harness = E2eApp::new(160, 40);
    set_source(
        &mut harness,
        "@bpm 120\nvoice lead on synth = \"c4 e4 g4 b4\"\n",
    );

    harness.app_mut().toggle_language_view_menu();
    let entries = &harness.app().language_view_menu.entries;
    assert!(entries.contains(&route(RouteCapability::Score, Language::SuperCollider)));
    assert!(entries.contains(&route(RouteCapability::Pattern, Language::SuperCollider)));
    assert!(entries.iter().all(|entry| entry.target != Language::Smf));
}

#[test]
fn pattern_edit_round_trips_through_explicit_tidal_route() {
    let mut harness = patterns();
    assert!(
        harness
            .app_mut()
            .switch_language_route(route(RouteCapability::Pattern, Language::Tidal))
    );
    let tidal = source(&harness);
    assert!(tidal.contains("p \"kick\" $ s \"bd ~ bd ~\""), "{tidal}");

    set_source(
        &mut harness,
        &tidal.replace("s \"bd ~ bd ~\"", "s \"bd bd bd bd\""),
    );
    assert!(
        harness
            .app_mut()
            .switch_language_route(route(RouteCapability::Pattern, Language::Neume))
    );
    let neume = source(&harness);
    assert!(neume.contains("voice kick on drums = \"bd bd bd bd\""));
    assert!(neume.contains("voice snare on drums = \"~ sn ~ sn\""));
    assert!(neume.contains("@bpm 124"));
}

#[test]
fn score_route_constructs_notation_without_claiming_pattern_semantics() {
    let mut harness = E2eApp::new(160, 40);
    set_source(
        &mut harness,
        "@bpm 120\nvoice lead on synth = \"c4 e4 g4 b4\"\n",
    );
    assert!(
        harness
            .app_mut()
            .switch_language_route(route(RouteCapability::Score, Language::Lilypond))
    );
    let lilypond = source(&harness);
    assert!(
        lilypond.contains('{') && lilypond.contains('}'),
        "{lilypond}"
    );
    assert_eq!(
        harness.app().active_translation_capability(),
        Some(RouteCapability::Score)
    );
}

#[test]
fn failed_explicit_route_preserves_buffer_and_active_language() {
    let mut harness = E2eApp::new(160, 40);
    harness.app_mut().active_language_view = Language::SuperCollider;
    set_source(&mut harness, ") ) ]");
    let before = source(&harness);

    assert!(
        !harness
            .app_mut()
            .switch_language_route(route(RouteCapability::Pattern, Language::Tidal))
    );
    assert_eq!(source(&harness), before);
    assert_eq!(harness.app().active_language_view, Language::SuperCollider);
    let message = harness
        .app()
        .snapshot
        .last_message()
        .expect("failed route diagnostic");
    assert!(message.error);
    assert!(message.text.contains("cyclic pattern"));
}

#[test]
fn scl_document_exposes_only_its_tuning_text_route() {
    let mut harness = E2eApp::new(160, 40);
    harness.app_mut().active_language_view = Language::Scl;
    set_source(&mut harness, "one\n1\n2/1\n");
    harness.app_mut().toggle_language_view_menu();
    assert_eq!(
        harness.app().language_view_menu.entries,
        vec![route(RouteCapability::Tuning, Language::Scl)]
    );
}

#[test]
fn neume_chord_list_exposes_only_its_harmony_text_route() {
    let mut harness = E2eApp::new(160, 40);
    set_source(
        &mut harness,
        "use org.neume.tonal.western exposing [chord_symbol]\nharmony = [chord_symbol('Dbmaj7'), chord_symbol('G7')]\n",
    );
    harness.app_mut().toggle_language_view_menu();
    assert_eq!(
        harness.app().language_view_menu.entries,
        vec![route(RouteCapability::Harmony, Language::Neume)]
    );
}

#[test]
fn musicxml_harmony_round_trip_retains_structural_slots_and_source() {
    let xml = r#"<?xml version="1.0"?>
<score-partwise version="4.0">
  <part-list><score-part id="P1"><part-name>Keys</part-name></score-part></part-list>
  <part id="P1"><measure number="1"><attributes><divisions>480</divisions></attributes>
    <harmony><offset>0</offset><root><root-step>B</root-step><root-alter>-1</root-alter></root>
      <kind>minor-seventh</kind>
    </harmony>
  </measure></part>
</score-partwise>"#;
    let mut harness = E2eApp::new(160, 40);
    harness.app_mut().active_language_view = Language::MusicXml;
    set_source(&mut harness, xml);

    harness.app_mut().toggle_language_view_menu();
    let entries = &harness.app().language_view_menu.entries;
    assert!(entries.contains(&route(RouteCapability::Harmony, Language::MusicXml)));
    assert!(entries.contains(&route(RouteCapability::Harmony, Language::Neume)));
    harness.app_mut().toggle_language_view_menu();

    assert!(
        harness
            .app_mut()
            .switch_language_route(route(RouteCapability::Harmony, Language::Neume))
    );
    assert!(source(&harness).contains("chord_symbol('Bbm7')"));
    assert!(
        harness
            .app_mut()
            .switch_language_route(route(RouteCapability::Harmony, Language::MusicXml))
    );
    assert_eq!(source(&harness), xml);
}
