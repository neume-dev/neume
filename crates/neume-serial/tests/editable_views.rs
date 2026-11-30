//! Law certification for schema-backed serial structural projections.

use std::sync::Arc;

use neume_serial::{
    IntervalClassVector, OrderedSeries, PitchClassSet, SerialProjectionFidelity,
    SerialSourceIdentities, SerialViewError, SeriesOptic, SeriesProjection, SeriesViewDocument,
    SetClassOptic, SetClassProjection, SetClassViewDocument,
};
use neume_structure::{
    DiagramId, EntityId, ExtensionField, ExtensionKey, ExtensionPayload, ExtensionValue,
};
use neume_transform::FocusRegistry;

fn context(value: u64) -> ExtensionPayload {
    ExtensionPayload::from_fields([ExtensionField::new(
        ExtensionKey::new("neume.serial.test.unselected").expect("key is valid"),
        ExtensionValue::Count(value),
    )])
    .expect("context field is unique")
}

fn sources(label: &[u8], cardinality: usize) -> SerialSourceIdentities {
    let document = DiagramId::from_canonical_slice(label);
    SerialSourceIdentities::new(
        document,
        (0..cardinality)
            .map(|index| EntityId::from_parent_canonical_slice(document, &index.to_le_bytes())),
    )
    .expect("source identities are unique")
}

fn set_documents() -> [SetClassViewDocument; 2] {
    [
        SetClassViewDocument::new(
            PitchClassSet::try_new([0, 4, 7]).expect("set is valid"),
            sources(b"first-set-document", 3),
            context(17),
        )
        .expect("document is valid"),
        SetClassViewDocument::new(
            PitchClassSet::try_new([2, 5, 9]).expect("set is valid"),
            sources(b"second-set-document", 3),
            context(29),
        )
        .expect("document is valid"),
    ]
}

fn series_documents() -> [SeriesViewDocument; 2] {
    [
        SeriesViewDocument::new(
            OrderedSeries::try_new([0, 1, 4, 2]).expect("series is valid"),
            sources(b"first-series-document", 4),
            context(31),
        )
        .expect("document is valid"),
        SeriesViewDocument::new(
            OrderedSeries::try_new([7, 3, 9, 0]).expect("series is valid"),
            sources(b"second-series-document", 4),
            context(43),
        )
        .expect("document is valid"),
    ]
}

#[test]
fn canonical_set_class_view_certifies_laws_and_preserves_embedding_identity_and_context() {
    let subjects = set_documents();
    let replacements = [
        SetClassProjection::new(PitchClassSet::try_new([0, 1, 4]).expect("set is valid"))
            .expect("set is canonical"),
        SetClassProjection::new(PitchClassSet::try_new([0, 2, 5]).expect("set is valid"))
            .expect("set is canonical"),
    ];
    let mut registry = FocusRegistry::new();
    let registration = registry
        .certify_and_register(Arc::new(SetClassOptic::new()), &subjects, &replacements)
        .expect("bounded GetPut, PutGet, PutPut, and complement laws hold");

    assert_eq!(registration.certificate().checked_subjects(), 2);
    assert_eq!(registration.certificate().checked_replacements(), 2);
    for subject in subjects {
        for replacement in &replacements {
            let edited = registry
                .replace(&registration, &subject, *replacement)
                .expect("supported set-class edit succeeds");
            assert_eq!(edited.sources(), subject.sources());
            assert_eq!(edited.context(), subject.context());
            assert_eq!(edited.embedding(), subject.embedding());
            assert_eq!(
                registry
                    .get(&registration, &edited)
                    .expect("typed prime-form analysis recovers the focus"),
                *replacement
            );
        }
    }
}

#[test]
fn ordered_series_view_certifies_laws_without_display_string_reparsing() {
    let subjects = series_documents();
    let replacements = [
        SeriesProjection::new(OrderedSeries::try_new([11, 8, 3, 5]).expect("series is valid")),
        SeriesProjection::new(OrderedSeries::try_new([2, 2, 7, 1]).expect("series is valid")),
    ];
    let mut registry = FocusRegistry::new();
    let registration = registry
        .certify_and_register(Arc::new(SeriesOptic::new()), &subjects, &replacements)
        .expect("bounded ordered-series laws hold");

    for subject in subjects {
        for replacement in &replacements {
            let edited = registry
                .replace(&registration, &subject, replacement.clone())
                .expect("supported series edit succeeds");
            assert_eq!(edited.sources(), subject.sources());
            assert_eq!(edited.context(), subject.context());
            assert_eq!(
                registry
                    .get(&registration, &edited)
                    .expect("typed ordered carrier recovers the focus"),
                *replacement
            );
        }
    }
}

#[test]
fn lossy_set_and_series_analyses_are_explicitly_read_only() {
    let set = set_documents().into_iter().next().expect("set exists");
    let vector = SetClassOptic::new().interval_vector_summary(&set);
    assert_eq!(vector.fidelity(), SerialProjectionFidelity::LossyReadOnly);
    assert_eq!(vector.complement().sources(), set.sources());
    assert!(matches!(
        vector.write_back(IntervalClassVector::new([0; 6])),
        Err(SerialViewError::ReadOnlyWriteBack {
            projection: "interval_class_vector",
            ..
        })
    ));

    let series = series_documents()
        .into_iter()
        .next()
        .expect("series exists");
    let aggregate = SeriesOptic::new().aggregate_summary(&series);
    assert_eq!(
        aggregate.fidelity(),
        SerialProjectionFidelity::LossyReadOnly
    );
    assert_eq!(aggregate.complement().context(), series.context());
    assert!(matches!(
        aggregate.write_back(PitchClassSet::empty()),
        Err(SerialViewError::ReadOnlyWriteBack {
            projection: "series_aggregate",
            ..
        })
    ));
}
