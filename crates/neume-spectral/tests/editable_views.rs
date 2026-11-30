//! Law certification for exact spectral structural projections.

use std::sync::Arc;

use neume_cat::instances::free_abelian::FreeAbelian;
use neume_spectral::{
    ExactRatioOptic, ExactRatioProjection, LatticePointOptic, LatticePointProjection,
    LatticeSonority, PrimeBasis, SpectralProjectionFidelity, SpectralSourceIdentities,
    SpectralViewDocument, SpectralViewError,
};
use neume_structure::{
    DiagramId, EntityId, ExtensionField, ExtensionKey, ExtensionPayload, ExtensionValue,
    TuningRatio,
};
use neume_transform::FocusRegistry;

fn ratio(numerator: u64, denominator: u64) -> TuningRatio {
    TuningRatio::new(numerator, denominator).expect("ratio is valid")
}

fn context(value: u64) -> ExtensionPayload {
    ExtensionPayload::from_fields([ExtensionField::new(
        ExtensionKey::new("neume.spectral.test.unselected").expect("key is valid"),
        ExtensionValue::Count(value),
    )])
    .expect("context field is unique")
}

fn sources(label: &[u8], cardinality: usize) -> SpectralSourceIdentities {
    let document = DiagramId::from_canonical_slice(label);
    SpectralSourceIdentities::new(
        document,
        (0..cardinality)
            .map(|index| EntityId::from_parent_canonical_slice(document, &index.to_le_bytes())),
    )
    .expect("source identities are unique")
}

fn documents() -> [SpectralViewDocument<3>; 2] {
    [
        SpectralViewDocument::new(
            LatticeSonority::new(
                PrimeBasis::five_limit(),
                [
                    FreeAbelian::from_coords([0, 0, 0]),
                    FreeAbelian::from_coords([-2, 0, 1]),
                    FreeAbelian::from_coords([-1, 1, 0]),
                ],
            )
            .expect("lattice is valid"),
            sources(b"first-spectral-document", 3),
            context(17),
        )
        .expect("document cardinality agrees"),
        SpectralViewDocument::new(
            LatticeSonority::new(
                PrimeBasis::five_limit(),
                [
                    FreeAbelian::from_coords([1, 0, 0]),
                    FreeAbelian::from_coords([0, 1, 0]),
                    FreeAbelian::from_coords([0, 0, 1]),
                ],
            )
            .expect("lattice is valid"),
            sources(b"second-spectral-document", 3),
            context(29),
        )
        .expect("document cardinality agrees"),
    ]
}

#[test]
fn lattice_point_view_certifies_laws_and_preserves_identity_context_and_basis() {
    let subjects = documents();
    let replacements = [
        LatticePointProjection::new([
            FreeAbelian::from_coords([0, 0, 0]),
            FreeAbelian::from_coords([1, -1, 0]),
            FreeAbelian::from_coords([-1, 0, 1]),
        ])
        .expect("focus is valid"),
        LatticePointProjection::new([
            FreeAbelian::from_coords([2, 0, 0]),
            FreeAbelian::from_coords([0, 2, 0]),
            FreeAbelian::from_coords([0, 0, 2]),
        ])
        .expect("focus is valid"),
    ];
    let mut registry = FocusRegistry::new();
    let registration = registry
        .certify_and_register(
            Arc::new(LatticePointOptic::<3>::new()),
            &subjects,
            &replacements,
        )
        .expect("bounded GetPut, PutGet, PutPut, and complement laws hold");

    assert_eq!(registration.certificate().checked_subjects(), 2);
    assert_eq!(registration.certificate().checked_replacements(), 2);
    for subject in subjects {
        for replacement in &replacements {
            let edited = registry
                .replace(&registration, &subject, replacement.clone())
                .expect("supported lattice edit succeeds");
            assert_eq!(edited.sources(), subject.sources());
            assert_eq!(edited.context(), subject.context());
            assert_eq!(edited.lattice().basis(), subject.lattice().basis());
            assert_eq!(
                registry
                    .get(&registration, &edited)
                    .expect("edited focus remains readable"),
                *replacement
            );
        }
    }
}

#[test]
fn exact_ratio_view_factors_typed_ratios_without_display_reparsing() {
    let subjects = documents();
    let replacements = [
        ExactRatioProjection::new([ratio(1, 1), ratio(9, 8), ratio(5, 4)]).expect("focus is valid"),
        ExactRatioProjection::new([ratio(2, 1), ratio(3, 2), ratio(5, 2)]).expect("focus is valid"),
    ];
    let mut registry = FocusRegistry::new();
    let registration = registry
        .certify_and_register(
            Arc::new(ExactRatioOptic::<3>::new()),
            &subjects,
            &replacements,
        )
        .expect("bounded exact-ratio laws hold");

    for subject in subjects {
        for replacement in &replacements {
            let edited = registry
                .replace(&registration, &subject, replacement.clone())
                .expect("basis-factorable ratio edit succeeds");
            assert_eq!(edited.sources(), subject.sources());
            assert_eq!(edited.context(), subject.context());
            assert_eq!(
                registry
                    .get(&registration, &edited)
                    .expect("typed prime factorization recovers exact ratios"),
                *replacement
            );
        }
    }
}

#[test]
fn outside_basis_and_rounded_cents_cannot_silently_write_back() {
    let subject = documents().into_iter().next().expect("subject exists");
    let mut registry = FocusRegistry::new();
    let valid =
        ExactRatioProjection::new([ratio(1, 1), ratio(3, 2), ratio(5, 4)]).expect("focus is valid");
    let registration = registry
        .certify_and_register(
            Arc::new(ExactRatioOptic::<3>::new()),
            std::slice::from_ref(&subject),
            std::slice::from_ref(&valid),
        )
        .expect("bounded exact-ratio laws hold");
    let outside = ExactRatioProjection::new([ratio(1, 1), ratio(7, 4), ratio(3, 2)])
        .expect("ratio focus itself is valid");
    assert!(registry.replace(&registration, &subject, outside).is_err());

    let cents = ExactRatioOptic::<3>::new()
        .approximate_cents(&subject)
        .expect("lossy summary can inspect exact ratios");
    assert_eq!(cents.fidelity(), SpectralProjectionFidelity::LossyReadOnly);
    assert_eq!(cents.complement().sources(), subject.sources());
    assert_eq!(cents.complement().context(), subject.context());
    assert!(matches!(
        cents.write_back([0, 701_955, 1_200_000]),
        Err(SpectralViewError::ReadOnlyWriteBack {
            projection: "approximate_cents",
            ..
        })
    ));
}
