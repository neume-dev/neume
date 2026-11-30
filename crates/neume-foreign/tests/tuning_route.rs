//! Laws for the tuning-only SCL route.

use neume_foreign::Language;
use neume_foreign::routes::{
    SclTuningCodec, TranslationPolicy, TuningComplement, TuningDocument, TuningSemanticLens,
    TuningTarget, tuning_codec,
};

const EDO: &str = "twelve equal\n12\n100.0\n200.0\n300.0\n400.0\n500.0\n600.0\n700.0\n800.0\n900.0\n1000.0\n1100.0\n2/1\n";
const JUST: &str = "five limit\n5\n9/8\n5/4\n3/2\n5/3\n2/1\n";

#[test]
fn scl_is_registered_only_as_tuning() {
    assert!(tuning_codec(Language::Scl).is_some());
    for language in Language::all()
        .iter()
        .copied()
        .filter(|language| *language != Language::Scl)
    {
        assert!(tuning_codec(language).is_none());
    }
}

#[test]
fn two_scala_witnesses_obey_get_put_and_constructor_projection() {
    for source in [EDO, JUST] {
        let codec = SclTuningCodec;
        let document = TuningDocument::text(Language::Scl, source, TuningComplement::default());
        let projection = codec.project(&document).expect("project SCL");
        let unchanged = codec
            .put(&document, &projection, TranslationPolicy::default())
            .expect("GetPut SCL");
        assert_eq!(unchanged.source, document.source);
        let constructed = codec
            .create(
                &projection.focus,
                TuningComplement::default(),
                TranslationPolicy::default(),
            )
            .expect("construct SCL");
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
fn native_tuning_edits_propagate_and_reference_state_is_retained() {
    let codec = SclTuningCodec;
    let document = TuningDocument::text(Language::Scl, EDO, TuningComplement::default());
    let edited = TuningDocument::text(
        Language::Scl,
        EDO.replacen("700.0", "702.0", 1),
        document.complement,
    );
    let projection = codec.project(&edited).expect("project native edit");
    assert!((projection.focus.cents[7] - 702.0).abs() < f64::EPSILON);
    assert_eq!(projection.focus.base_key, 69);
    assert!((projection.focus.base_hz - 440.0).abs() < f32::EPSILON);
}
