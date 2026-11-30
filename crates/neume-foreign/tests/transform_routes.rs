//! Capability and lens laws for typed structural transform routes.

use neume_foreign::Language;
use neume_foreign::routes::{
    NeumeTransformCodec, SuperColliderTransformCodec, TidalTransformCodec, TransformComplement,
    TransformDocument, TransformSemanticLens, TransformTarget, TranslationPolicy, transform_codec,
    translate_transform,
};

const TIDAL_FAST: &str = r#"d1 $ fast 2 $ s "bd ~ sd ~"
"#;
const TIDAL_EVERY: &str = r#"p "hats" $ every 3 rev $ s "hh hh:1 hh hh:1"
"#;
const NEUME_CHAIN: &str = r#"@bpm 120
voice lead on synth = "c4 e4 g4 b4" |> fast(2) |> rev
"#;

#[test]
fn registry_exposes_only_structural_transform_languages() {
    for language in [Language::Neume, Language::Tidal, Language::SuperCollider] {
        assert!(transform_codec(language).is_some());
    }
    for language in [
        Language::TidalMini,
        Language::Lilypond,
        Language::Abc,
        Language::Csound,
        Language::MusicXml,
        Language::Smf,
        Language::Scl,
    ] {
        assert!(transform_codec(language).is_none());
    }
}

#[test]
fn two_tidal_witnesses_obey_get_put_and_constructor_projection() {
    for source in [TIDAL_FAST, TIDAL_EVERY] {
        let codec = TidalTransformCodec;
        let document =
            TransformDocument::text(Language::Tidal, source, TransformComplement::default());
        let projection = codec.project(&document).expect("project Tidal transform");
        let unchanged = codec
            .put(&document, &projection, TranslationPolicy::default())
            .expect("GetPut Tidal transform");
        assert_eq!(unchanged.source, document.source);
        let constructed = codec
            .create(
                &projection.focus,
                projection.complement,
                TranslationPolicy::default(),
            )
            .expect("construct Tidal transform");
        assert_eq!(
            codec
                .project(&constructed)
                .expect("project Tidal construction")
                .focus,
            projection.focus
        );
    }
}

#[test]
fn neume_and_tidal_share_typed_transform_terms() {
    let neume =
        TransformDocument::text(Language::Neume, NEUME_CHAIN, TransformComplement::default());
    let expected = NeumeTransformCodec
        .project(&neume)
        .expect("project Neume transforms")
        .focus;
    let tidal = translate_transform(&neume, Language::Tidal, TranslationPolicy::default())
        .expect("Neume to Tidal");
    assert_eq!(
        TidalTransformCodec
            .project(&tidal)
            .expect("project translated Tidal")
            .focus,
        expected
    );
    let returned = translate_transform(&tidal, Language::Neume, TranslationPolicy::default())
        .expect("Tidal to Neume");
    assert_eq!(
        NeumeTransformCodec
            .project(&returned)
            .expect("project returned Neume")
            .focus,
        expected
    );
}

#[test]
fn supercollider_transform_target_accepts_identity_only() {
    let source =
        TransformDocument::text(Language::Tidal, TIDAL_FAST, TransformComplement::default());
    let projection = TidalTransformCodec
        .project(&source)
        .expect("project nonidentity");
    let error = SuperColliderTransformCodec
        .create(
            &projection.focus,
            projection.complement,
            TranslationPolicy::default(),
        )
        .expect_err("nonidentity is outside the finite engine target");
    assert!(error.to_string().contains("identity transform only"));
}
