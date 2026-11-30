//! Executable checks for the harmony section of the translation tutorial.

use neume_foreign::Language;
use neume_foreign::routes::{
    ForeignDocument, RouteCapability, ScoreRouteError, TranslationPolicy, translate_with_capability,
};

const MUSICXML: &str = include_str!("../../../book/src/tutorials/fixtures/harmony.musicxml");

#[test]
fn tutorial_musicxml_harmony_translates_structurally_to_neume() {
    let source = ForeignDocument::text(Language::MusicXml, MUSICXML);
    let translated = translate_with_capability(
        &source,
        Language::Neume,
        RouteCapability::Harmony,
        TranslationPolicy::default(),
    )
    .expect("tutorial harmony translation");

    assert_eq!(
        translated.source().as_text(),
        Some(
            "use org.neume.tonal.western as tonal exposing [chord_symbol]\n\
harmony = [chord_symbol('Dbmaj7'), chord_symbol('G7'), chord_symbol('Cm9')]\n"
        )
    );
}

#[test]
fn tutorial_raw_neume_harmony_cannot_invent_musicxml_slots() {
    let source = ForeignDocument::text(
        Language::Neume,
        "use org.neume.tonal.western exposing [chord_symbol]\n\
harmony = [chord_symbol('Dbmaj7'), chord_symbol('G7'), chord_symbol('Cm9')]\n",
    );
    let error = translate_with_capability(
        &source,
        Language::MusicXml,
        RouteCapability::Harmony,
        TranslationPolicy::default(),
    )
    .expect_err("raw Neume lacks MusicXML identity and onset slots");

    assert!(matches!(error, ScoreRouteError::UnsupportedFocus { .. }));
}
