//! Laws and constructive boundaries for spelling-aware harmony routes.

use neume_foreign::Language;
use neume_foreign::bridges::{
    NotationHarmony, NotationVoice, StructuralMusicXmlProjection, emit_structural_musicxml,
};
use neume_foreign::routes::{
    HarmonyComplement, HarmonyDocument, HarmonySemanticLens, HarmonyTarget, MusicXmlHarmonyCodec,
    NeumeHarmonyCodec, NeumeHarmonyItem, ScoreRouteError, TranslationPolicy, translate_harmony,
};
use neume_structure::EntityId;
use neume_tonal::{ChordSymbol, TonalChord, TonalSonority};

fn chord(symbol: &str) -> TonalChord {
    match ChordSymbol::parse(symbol).unwrap().into_sonority() {
        TonalSonority::Chord(chord) => chord,
        TonalSonority::Polychord(_) => panic!("test requires one tonal chord"),
    }
}

fn id(label: &str) -> EntityId {
    EntityId::from_canonical_slice(label.as_bytes())
}

fn neume_document() -> HarmonyDocument {
    HarmonyDocument::text(
        Language::Neume,
        "@bpm 96\nuse org.neume.tonal.western as tonal exposing [chord_symbol]\nharmony = [chord_symbol('Dbmaj7'), chord_symbol('G7'), chord_symbol('Cm9')]\ncaption = 'turnaround'\n",
        HarmonyComplement::default(),
    )
}

fn musicxml_document(symbols: &[&str]) -> HarmonyDocument {
    let voice_id = id("voice-1");
    let voice = NotationVoice::new(voice_id, "P1", "Piano").unwrap();
    let harmonies = symbols
        .iter()
        .enumerate()
        .map(|(index, symbol)| {
            NotationHarmony::new(
                id(&format!("harmony-{index}")),
                voice_id,
                i64::try_from(index).unwrap() * 480,
                chord(symbol),
            )
            .unwrap()
        })
        .collect::<Vec<_>>();
    let projection = StructuralMusicXmlProjection::new(480, [voice], harmonies).unwrap();
    let source = String::from_utf8(emit_structural_musicxml(&projection).unwrap()).unwrap();
    HarmonyDocument::text(Language::MusicXml, source, HarmonyComplement::default())
}

#[test]
fn neume_get_put_preserves_exact_source_and_removes_chords_from_complement() {
    let codec = NeumeHarmonyCodec;
    let original = neume_document();
    let projection = codec.project(&original).unwrap();
    assert_eq!(projection.focus.len(), 3);
    assert_eq!(projection.focus[0], chord("Dbmaj7"));
    assert_eq!(
        projection
            .complement
            .neume_items
            .iter()
            .filter(|item| matches!(item, NeumeHarmonyItem::ChordList { .. }))
            .count(),
        1
    );
    let restored = codec
        .put(&original, &projection, TranslationPolicy::default())
        .unwrap();
    assert_eq!(restored.source, original.source);
    assert_eq!(codec.project(&restored).unwrap(), projection);
}

#[test]
fn musicxml_get_put_preserves_exact_source_and_chord_free_skeleton() {
    let codec = MusicXmlHarmonyCodec;
    let original = musicxml_document(&["Cmaj7", "Dbmaj13(#11,no5)/Ab"]);
    let projection = codec.project(&original).unwrap();
    let skeleton = projection.complement.musicxml.as_ref().unwrap();
    assert_eq!(skeleton.divisions, 480);
    assert_eq!(skeleton.voices.len(), 1);
    assert_eq!(skeleton.slots.len(), 2);
    assert_eq!(skeleton.slots[1].onset, 480);
    assert!(!format!("{skeleton:?}").contains("Dbmaj13"));
    let restored = codec
        .put(&original, &projection, TranslationPolicy::default())
        .unwrap();
    assert_eq!(restored.source, original.source);
    assert_eq!(codec.project(&restored).unwrap(), projection);
}

#[test]
fn neume_put_get_put_put_and_determinism_hold() {
    let codec = NeumeHarmonyCodec;
    let original = neume_document();
    let mut replacement = codec.project(&original).unwrap();
    replacement.focus = vec![chord("C#maj7"), chord("F#m7"), chord("G#7")];
    let once = codec
        .put(&original, &replacement, TranslationPolicy::default())
        .unwrap();
    assert_eq!(codec.project(&once).unwrap().focus, replacement.focus);
    let twice = codec
        .put(&once, &replacement, TranslationPolicy::default())
        .unwrap();
    let direct = codec
        .put(&original, &replacement, TranslationPolicy::default())
        .unwrap();
    assert_eq!(once.source, direct.source);
    assert_eq!(twice.source, direct.source);
    assert!(
        once.source
            .as_text()
            .unwrap()
            .contains("caption = 'turnaround'")
    );
}

#[test]
fn musicxml_put_get_put_put_and_complex_chord_hold() {
    let codec = MusicXmlHarmonyCodec;
    let original = musicxml_document(&["C", "G7"]);
    let mut replacement = codec.project(&original).unwrap();
    let skeleton_before = replacement.complement.musicxml.clone();
    replacement.focus = vec![chord("Dbmaj13(#11,no5)/Ab"), chord("Bbm9")];
    let once = codec
        .put(&original, &replacement, TranslationPolicy::default())
        .unwrap();
    let reparsed = codec.project(&once).unwrap();
    assert_eq!(reparsed.focus, replacement.focus);
    assert_eq!(reparsed.complement.musicxml, skeleton_before);
    let twice = codec
        .put(&once, &replacement, TranslationPolicy::default())
        .unwrap();
    let direct = codec
        .put(&original, &replacement, TranslationPolicy::default())
        .unwrap();
    assert_eq!(once.source, direct.source);
    assert_eq!(twice.source, direct.source);
}

#[test]
fn spelling_is_structural_not_pitch_class_inference() {
    let document = HarmonyDocument::text(
        Language::Neume,
        "use org.neume.tonal.western exposing [chord_symbol]\nharmony = [chord_symbol('C#maj7'), chord_symbol('Dbmaj7'), chord_symbol('Dbmaj13(#11,no5)/Ab')]\n",
        HarmonyComplement::default(),
    );
    let focus = NeumeHarmonyCodec.project(&document).unwrap().focus;
    assert_ne!(focus[0], focus[1]);
    assert_eq!(focus[0].realize(), focus[1].realize());
    assert_eq!(focus[2], chord("Dbmaj13(#11,no5)/Ab"));
}

#[test]
fn native_edits_propagate_in_both_languages() {
    let neume = HarmonyDocument::text(
        Language::Neume,
        "use org.neume.tonal.western exposing [chord_symbol]\nharmony = [chord_symbol('Eb7')]\n",
        HarmonyComplement::default(),
    );
    assert_eq!(
        NeumeHarmonyCodec.project(&neume).unwrap().focus,
        [chord("Eb7")]
    );

    let musicxml = musicxml_document(&["F#dim7"]);
    assert_eq!(
        MusicXmlHarmonyCodec.project(&musicxml).unwrap().focus,
        [chord("F#dim7")]
    );
}

#[test]
fn musicxml_to_neume_is_a_bona_fide_structural_translation() {
    let source = musicxml_document(&["Dbmaj7", "G7", "Cm9"]);
    let translated =
        translate_harmony(&source, Language::Neume, TranslationPolicy::default()).unwrap();
    let text = translated.source.as_text().unwrap();
    assert!(text.contains("use org.neume.tonal.western as tonal exposing [chord_symbol]"));
    assert!(text.contains("harmony = [chord_symbol('Dbmaj7')"));
    assert_eq!(
        NeumeHarmonyCodec.project(&translated).unwrap().focus,
        MusicXmlHarmonyCodec.project(&source).unwrap().focus
    );
}

#[test]
fn neume_to_musicxml_rejects_missing_identity_and_timing_carrier() {
    assert!(matches!(
        translate_harmony(
            &neume_document(),
            Language::MusicXml,
            TranslationPolicy::default()
        ),
        Err(ScoreRouteError::UnsupportedFocus { .. })
    ));
}

#[test]
fn musicxml_constructor_rejects_arity_change_instead_of_inventing_onsets() {
    let codec = MusicXmlHarmonyCodec;
    let source = musicxml_document(&["C", "G"]);
    let mut projection = codec.project(&source).unwrap();
    projection.focus.push(chord("F"));
    assert!(matches!(
        codec.create(
            &projection.focus,
            projection.complement,
            TranslationPolicy::default()
        ),
        Err(ScoreRouteError::UnsupportedFocus { .. })
    ));
}

#[test]
fn neume_rejects_polychords_mixed_lists_and_missing_package_import() {
    for source in [
        "use org.neume.tonal.western exposing [chord_symbol]\nharmony = [chord_symbol('C|G')]\n",
        "use org.neume.tonal.western exposing [chord_symbol]\nharmony = [chord_symbol('C'), 3]\n",
        "harmony = [chord_symbol('C')]\n",
    ] {
        let document = HarmonyDocument::text(Language::Neume, source, HarmonyComplement::default());
        assert!(matches!(
            NeumeHarmonyCodec.project(&document),
            Err(ScoreRouteError::UnsupportedSource { .. })
        ));
    }
}

#[test]
fn coincident_musicxml_notes_do_not_infer_harmony() {
    let source = r#"<?xml version="1.0" encoding="UTF-8"?>
<score-partwise version="4.0">
  <part-list><score-part id="P1"><part-name>Piano</part-name></score-part></part-list>
  <part id="P1"><measure number="1"><attributes><divisions>480</divisions></attributes>
    <note><pitch><step>C</step><octave>4</octave></pitch><duration>480</duration></note>
    <note><chord/><pitch><step>E</step><octave>4</octave></pitch><duration>480</duration></note>
    <note><chord/><pitch><step>G</step><octave>4</octave></pitch><duration>480</duration></note>
  </measure></part>
</score-partwise>"#;
    let document = HarmonyDocument::text(Language::MusicXml, source, HarmonyComplement::default());
    assert!(matches!(
        MusicXmlHarmonyCodec.project(&document),
        Err(ScoreRouteError::UnsupportedSource { .. })
    ));
}
