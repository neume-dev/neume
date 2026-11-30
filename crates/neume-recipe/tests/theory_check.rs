//! Complete finite and deliberate-negative bundle-section merge law checks.

use neume_recipe::instances::identity_section_merge::IdentitySectionMerge;
use neume_recipe::instances::neume_genre_section_merge::{
    NeumeGenreSectionMerge, registered_bundles as neume_bundles, registered_genres as neume_genres,
};
use neume_recipe::instances::pitch_axis_section_merge::{
    PitchAxisSectionMerge, registered_bundles as pitch_bundles, registered_recipes as pitch_recipes,
};
use neume_recipe::instances::string_modulus_section_merge::{
    StringModulusSectionMerge, registered_bundles, registered_names,
};
use neume_recipe::laws::{BundleSectionMerge, check_section_merge_model};
use panproto_gat::ModelValue;

#[test]
fn identity_section_merge_satisfies_equations() {
    // Small genre carrier; bundle carrier matches since lift is identity.
    let genres: Vec<i64> = (-2..=2).collect();
    let bundles: Vec<i64> = genres.clone();
    let violations = check_section_merge_model::<IdentitySectionMerge>(
        "IdentitySectionMerge",
        &genres,
        &bundles,
    )
    .expect("check_model");
    assert!(
        violations.is_empty(),
        "IdentitySectionMerge violates bundle-section merge axioms: {violations:#?}"
    );
}

#[test]
fn string_modulus_section_merge_satisfies_equations() {
    // Non-trivial bundle-section merge: Genre = recipe-name String, Bundle =
    // (name, modulus). check_model enumerates section retraction on every
    // complete registered carriers and merge_preservation on every
    // (g1, g2) pair of registered names.
    let genres = registered_names();
    let bundles = registered_bundles();
    let violations = check_section_merge_model::<StringModulusSectionMerge>(
        "StringModulusSectionMerge",
        &genres,
        &bundles,
    )
    .expect("check_model");
    assert!(
        violations.is_empty(),
        "StringModulusSectionMerge violates bundle-section merge axioms: {violations:#?}"
    );
}

#[test]
fn pitch_axis_section_merge_satisfies_axioms() {
    // Complete finite pitch registry: one section-retraction assignment per
    // registered recipe and every ordered recipe pair for merge preservation.
    let genres = pitch_recipes();
    let bundles = pitch_bundles();
    let violations = check_section_merge_model::<PitchAxisSectionMerge>(
        "PitchAxisSectionMerge",
        &genres,
        &bundles,
    )
    .expect("check_model");
    assert!(
        violations.is_empty(),
        "PitchAxisSectionMerge violates bundle-section merge axioms: {violations:#?}"
    );
}

#[test]
fn neume_genre_section_merge_satisfies_axioms() {
    // The multi-axis neume Genre bundle-section merge. Pitch + rhythm + space wired
    // to real `Arc<dyn DynTrait>` instances. 75 Genres in the carrier ⇒
    // 75 × 75 = 5625 merge-preservation pairs plus 75
    // section-retraction assignments, exhaustively over this registry.
    let genres = neume_genres();
    let bundles = neume_bundles();
    let violations = check_section_merge_model::<NeumeGenreSectionMerge>(
        "NeumeGenreSectionMerge",
        &genres,
        &bundles,
    )
    .expect("check_model");
    assert!(
        violations.is_empty(),
        "NeumeGenreSectionMerge violates bundle-section merge axioms: {violations:#?}"
    );
}

#[test]
fn identity_section_merge_works_on_larger_carrier() {
    // This is exhaustive only for the declared 11-value finite model: 11
    // section-retraction assignments and 121 merge-preservation pairs.
    let genres: Vec<i64> = (-5..=5).collect();
    let bundles: Vec<i64> = genres.clone();
    let violations = check_section_merge_model::<IdentitySectionMerge>(
        "IdentitySectionMerge-large",
        &genres,
        &bundles,
    )
    .expect("check_model");
    assert!(
        violations.is_empty(),
        "IdentitySectionMerge violates bundle-section merge axioms on larger carrier: {violations:#?}"
    );
}

struct BrokenMergePreservation;

impl BundleSectionMerge for BrokenMergePreservation {
    type Genre = i64;
    type Bundle = i64;
    type LiftError = std::convert::Infallible;

    fn genre_to_value(value: &Self::Genre) -> ModelValue {
        ModelValue::Int(*value)
    }

    fn genre_from_value(value: &ModelValue) -> Result<Self::Genre, String> {
        match value {
            ModelValue::Int(value) => Ok(*value),
            other => Err(format!("expected Int, got {other:?}")),
        }
    }

    fn bundle_to_value(value: &Self::Bundle) -> ModelValue {
        ModelValue::Int(*value)
    }

    fn bundle_from_value(value: &ModelValue) -> Result<Self::Bundle, String> {
        Self::genre_from_value(value)
    }

    fn lift(value: &Self::Genre) -> Result<Self::Bundle, Self::LiftError> {
        Ok(*value)
    }

    fn project(value: &Self::Bundle) -> Self::Genre {
        *value
    }

    fn merge_genre(left: &Self::Genre, right: &Self::Genre) -> Self::Genre {
        (*left).max(*right)
    }

    fn merge_bundle(left: &Self::Bundle, right: &Self::Bundle) -> Self::Bundle {
        (*left).min(*right)
    }
}

#[test]
fn broken_merge_homomorphism_retains_the_exact_law_and_witness() {
    let carrier = [0, 1];
    let violations = check_section_merge_model::<BrokenMergePreservation>(
        "BrokenMergePreservation",
        &carrier,
        &carrier,
    )
    .expect("checker executes");
    let violation = violations
        .iter()
        .find(|violation| violation.equation.as_ref() == "merge_preservation")
        .expect("max metadata plus min bundles must violate merge preservation");
    assert_eq!(violation.equation.as_ref(), "merge_preservation");
    assert_eq!(violation.assignment.get("g1"), Some(&ModelValue::Int(0)));
    assert_eq!(violation.assignment.get("g2"), Some(&ModelValue::Int(1)));
}
