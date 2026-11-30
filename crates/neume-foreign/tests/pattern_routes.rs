//! Capability and lens laws for cyclic pattern routes.

use std::collections::BTreeMap;

use neume_core::ticks::QUARTER;
use neume_core::{AnnotatedMidiEvent, MidiEvent, Pattern};
use neume_foreign::Language;
use neume_foreign::routes::{
    NeumePatternCodec, PatternComplement, PatternDocument, PatternSemanticLens, PatternTarget,
    ScoreRouteError, SuperColliderPatternCodec, TidalPatternCodec, TranslationPolicy,
    pattern_codec, translate_pattern,
};

const NEUME_DRUMS: &str = r#"@bpm 120
voice kick on drums = "bd ~ bd ~"
voice hats on drums = "hh hh:1 hh hh:1"
"#;

const TIDAL_MELODY: &str = r#"p "lead" $ n "c4 e4 g4 b4"
p "pulse" $ s "bd ~ sd ~"
"#;

#[test]
fn registry_exposes_only_languages_with_cyclic_pattern_routes() {
    for language in [
        Language::Neume,
        Language::Tidal,
        Language::TidalMini,
        Language::SuperCollider,
    ] {
        assert!(pattern_codec(language).is_some(), "missing {language:?}");
    }
    for language in [
        Language::Lilypond,
        Language::Abc,
        Language::Csound,
        Language::MusicXml,
        Language::Smf,
        Language::Scl,
    ] {
        assert!(pattern_codec(language).is_none(), "unexpected {language:?}");
    }
}

#[test]
fn two_native_witnesses_obey_get_put_and_constructor_projection() {
    let policy = TranslationPolicy::default();
    let witnesses = [
        PatternDocument::text(Language::Neume, NEUME_DRUMS, PatternComplement::default()),
        PatternDocument::text(Language::Tidal, TIDAL_MELODY, PatternComplement::default()),
    ];

    for document in witnesses {
        let codec = pattern_codec(document.language).expect("registered source");
        let projection = codec.project(&document).expect("project witness");
        let unchanged = codec
            .put(&document, &projection, policy)
            .expect("GetPut witness");
        assert_eq!(unchanged.source, document.source);

        let constructed = codec
            .create(&projection.focus, PatternComplement::default(), policy)
            .expect("construct witness");
        assert_eq!(
            codec
                .project(&constructed)
                .expect("project construction")
                .focus,
            projection.focus
        );
    }
}

#[test]
fn neume_and_tidal_translate_bona_fide_patterns_in_both_directions() {
    let policy = TranslationPolicy::default();
    let neume = PatternDocument::text(Language::Neume, NEUME_DRUMS, PatternComplement::default());
    let expected = NeumePatternCodec
        .project(&neume)
        .expect("project Neume")
        .focus;
    let tidal = translate_pattern(&neume, Language::Tidal, policy).expect("Neume to Tidal");
    assert_eq!(
        TidalPatternCodec
            .project(&tidal)
            .expect("project Tidal")
            .focus,
        expected
    );
    let returned = translate_pattern(&tidal, Language::Neume, policy).expect("Tidal to Neume");
    assert_eq!(
        NeumePatternCodec
            .project(&returned)
            .expect("project returned Neume")
            .focus,
        expected
    );
}

#[test]
fn supercollider_constructor_is_a_lawful_finite_one_cycle_target() {
    let pattern = Pattern::from_events(
        [60, 64, 67, 71]
            .into_iter()
            .enumerate()
            .map(|(index, pitch)| {
                AnnotatedMidiEvent::from_midi(
                    MidiEvent::new(index as i64 * QUARTER, QUARTER, pitch, 96, 0)
                        .expect("valid event"),
                )
            }),
        "lead",
    );
    let focus = BTreeMap::from([("lead".to_owned(), pattern)]);
    let document = SuperColliderPatternCodec
        .create(
            &focus,
            PatternComplement::default(),
            TranslationPolicy::default(),
        )
        .expect("construct SuperCollider");
    assert_eq!(
        SuperColliderPatternCodec
            .project(&document)
            .expect("project SuperCollider")
            .focus,
        focus
    );
}

#[test]
fn pattern_route_rejects_transforms_and_target_controls() {
    for source in [
        r#"d1 $ fast 2 $ s "bd sd""#,
        r#"d1 $ s "bd sd" # gain "0.8""#,
    ] {
        let error = TidalPatternCodec
            .project(&PatternDocument::text(
                Language::Tidal,
                source,
                PatternComplement::default(),
            ))
            .expect_err("non-base pattern semantics belong elsewhere");
        assert!(matches!(error, ScoreRouteError::UnsupportedSource { .. }));
    }
}
