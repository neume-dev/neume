//! Integration tests: certify bundled fibration instances against the
//! Fibration theory via `panproto_gat::check_model`.

use neume_recipe::instances::identity_fibration::IdentityFibration;
use neume_recipe::instances::neume_genre_fibration::{
    registered_bundles as neume_bundles, registered_genres as neume_genres, NeumeGenreFibration,
};
use neume_recipe::instances::pitch_axis_fibration::{
    registered_bundles as pitch_bundles, registered_recipes as pitch_recipes, PitchAxisFibration,
};
use neume_recipe::instances::string_modulus::{
    registered_bundles, registered_names, StringModulusFibration,
};
use neume_recipe::laws::check_fibration_model;

#[test]
fn identity_fibration_satisfies_fibration_axioms() {
    // Small genre carrier; bundle carrier matches since lift is identity.
    let genres: Vec<i64> = (-2..=2).collect();
    let bundles: Vec<i64> = genres.clone();
    let violations = check_fibration_model::<IdentityFibration>(
        "IdentityFibration",
        &genres,
        &bundles,
    )
    .expect("check_model");
    assert!(
        violations.is_empty(),
        "IdentityFibration violates fibration axioms: {violations:#?}"
    );
}

#[test]
fn string_modulus_fibration_satisfies_axioms() {
    // Non-trivial fibration: Genre = recipe-name String, Bundle =
    // (name, modulus). check_model enumerates round_trip on every
    // registered bundle and colimit_preservation on every (g1, g2) pair
    // of registered names — both axioms must hold to certify the lift /
    // project / pushout structure is a real fibration.
    let genres = registered_names();
    let bundles = registered_bundles();
    let violations = check_fibration_model::<StringModulusFibration>(
        "StringModulusFibration",
        &genres,
        &bundles,
    )
    .expect("check_model");
    assert!(
        violations.is_empty(),
        "StringModulusFibration violates fibration axioms: {violations:#?}"
    );
}

#[test]
fn pitch_axis_fibration_satisfies_axioms() {
    // The concrete neume fibration restricted to the pitch axis. Genre =
    // recipe name; Bundle wraps a real Arc<dyn DynGis>. check_model
    // enumerates round_trip on every registered bundle (4) and
    // colimit_preservation on every (g1, g2) name pair (16), confirming
    // that lift / project / pushout form a valid fibration over the
    // real recipe registry.
    let genres = pitch_recipes();
    let bundles = pitch_bundles();
    let violations = check_fibration_model::<PitchAxisFibration>(
        "PitchAxisFibration",
        &genres,
        &bundles,
    )
    .expect("check_model");
    assert!(
        violations.is_empty(),
        "PitchAxisFibration violates fibration axioms: {violations:#?}"
    );
}

#[test]
fn neume_genre_fibration_satisfies_axioms() {
    // The multi-axis neume Genre fibration. Pitch + rhythm + space wired
    // to real `Arc<dyn DynTrait>` instances. 75 Genres in the carrier ⇒
    // 75 × 75 = 5625 colimit_preservation triples + 75 round_trip
    // assignments. check_model enumerates exhaustively under unbounded
    // options.
    let genres = neume_genres();
    let bundles = neume_bundles();
    let violations = check_fibration_model::<NeumeGenreFibration>(
        "NeumeGenreFibration",
        &genres,
        &bundles,
    )
    .expect("check_model");
    assert!(
        violations.is_empty(),
        "NeumeGenreFibration violates fibration axioms: {violations:#?}"
    );
}

#[test]
fn identity_fibration_works_on_larger_carrier() {
    // Confirm scaling: 11-element carrier yields 11^2 = 121 round_trip
    // assignments and 11^3 = 1331 colimit_preservation triples.
    let genres: Vec<i64> = (-5..=5).collect();
    let bundles: Vec<i64> = genres.clone();
    let violations = check_fibration_model::<IdentityFibration>(
        "IdentityFibration-large",
        &genres,
        &bundles,
    )
    .expect("check_model");
    assert!(
        violations.is_empty(),
        "IdentityFibration violates fibration axioms on larger carrier: {violations:#?}"
    );
}
