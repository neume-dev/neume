//! Editor span extraction over documents constructed by native routes.

use neume_foreign::Language;
use neume_foreign::routes::{
    ForeignDocument, RouteCapability, TranslationPolicy, translate_with_capability,
};
use neume_foreign::views::voice_spans::{
    extract_voice_event_spans_for_language, extract_voice_spans_for_language,
};

#[test]
fn score_targets_expose_native_voice_spans() {
    let source = ForeignDocument::text(
        Language::Neume,
        "@bpm 120\n@title 'span witness'\nvoice lead on synth = \"c4 d4 e4 f4\"\n",
    );
    for target in [Language::SuperCollider, Language::Csound, Language::Abc] {
        let document = translate_with_capability(
            &source,
            target,
            RouteCapability::Score,
            TranslationPolicy::default(),
        )
        .expect("construct score target");
        let text = document.source().as_text().expect("text target");
        let spans = extract_voice_spans_for_language(target, text);
        let (_, span) = spans
            .iter()
            .find(|(name, _)| name == "lead")
            .unwrap_or_else(|| panic!("{target:?} lead span missing from {text:?}"));
        assert!(
            !text[span.byte_start as usize..span.byte_end as usize].is_empty(),
            "{target:?} span must index its native source"
        );
    }
}

#[test]
fn tidal_pattern_target_exposes_binding_and_event_spans() {
    let source = ForeignDocument::text(
        Language::Neume,
        "@bpm 120\nvoice kick on drums = \"bd ~ bd ~\"\n",
    );
    let document = translate_with_capability(
        &source,
        Language::Tidal,
        RouteCapability::Pattern,
        TranslationPolicy::default(),
    )
    .expect("construct Tidal pattern");
    let text = document.source().as_text().expect("Tidal text");
    let voice_spans = extract_voice_spans_for_language(Language::Tidal, text);
    assert!(voice_spans.iter().any(|(name, _)| name == "kick"));
    let event_spans = extract_voice_event_spans_for_language(Language::Tidal, text);
    let kick = event_spans.get("kick").expect("kick event spans");
    assert_eq!(kick.len(), 2);
    for span in kick {
        assert_eq!(
            &text[span.byte_start as usize..span.byte_end as usize],
            "bd"
        );
    }
}
