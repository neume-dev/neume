//! Integration laws for public state-based recipe lenses.

use std::sync::Arc;

use neume_recipe::{
    BridgeError, RecipeBridge, RecipeComplement, RecipeGet, RecipePut, nineteen_edo_to_twelve_tet,
    resolve_pitch_gis, twelve_to_nineteen_edo, twelve_to_twenty_four_edo,
    twenty_four_edo_to_twelve_tet,
};
use panproto_gat::ModelValue;

fn assert_same_lens(left: &RecipeBridge, right: &RecipeBridge) {
    assert_eq!(left.view_carrier(), right.view_carrier());
    for source in left.source().carrier() {
        let left_state = left.capture(&source).unwrap();
        let right_state = right.capture(&source).unwrap();
        assert_eq!(left_state, right_state);
        assert_eq!(
            left.get(&left_state).unwrap(),
            right.get(&right_state).unwrap()
        );
        for view in left.view_carrier() {
            assert_eq!(
                left.put(&left_state, view),
                right.put(&right_state, view),
                "put behavior differs for source {source:?}, view {view:?}"
            );
        }
    }
}

#[test]
fn bundled_bridges_publish_bounded_law_evidence() {
    for bridge in [
        twelve_to_twenty_four_edo(),
        twenty_four_edo_to_twelve_tet(),
        twelve_to_nineteen_edo(),
        nineteen_edo_to_twelve_tet(),
    ] {
        let checked = bridge.check_laws().unwrap();
        assert_eq!(bridge.evidence(), &checked);
        assert_eq!(checked.get_put_cases, checked.source_states);
        assert!(checked.put_get_cases > 0);
        assert!(checked.put_put_cases > 0);
    }
}

#[test]
fn identity_is_neutral_on_both_sides() {
    let bridge = twelve_to_twenty_four_edo();
    let source_identity = RecipeBridge::identity(resolve_pitch_gis("12tet").unwrap()).unwrap();
    let target_identity = RecipeBridge::identity(resolve_pitch_gis("24edo").unwrap()).unwrap();

    let left_identity = source_identity.compose("left_identity", &bridge).unwrap();
    let right_identity = bridge.compose("right_identity", &target_identity).unwrap();

    assert_same_lens(&left_identity, &bridge);
    assert_same_lens(&right_identity, &bridge);
}

#[test]
fn composition_is_associative_with_flattened_complements() {
    let first = twelve_to_twenty_four_edo();
    let second = twenty_four_edo_to_twelve_tet();
    let third = twelve_to_nineteen_edo();

    let left = first
        .compose("first_second", &second)
        .unwrap()
        .compose("left_associated", &third)
        .unwrap();
    let right_tail = second.compose("second_third", &third).unwrap();
    let right = first.compose("right_associated", &right_tail).unwrap();

    assert_same_lens(&left, &right);
    assert_eq!(left.evidence(), right.evidence());
}

#[test]
fn construction_rejects_an_unlawful_put() {
    let domain = resolve_pitch_gis("12tet").unwrap();
    let get: RecipeGet = Arc::new(|value| Ok(value.clone()));
    let put: RecipePut = Arc::new(|source, _| Ok(source.clone()));
    let complement: RecipeComplement = Arc::new(|_| Ok(ModelValue::Null));
    let result = RecipeBridge::new(
        "broken_put",
        Arc::clone(&domain),
        domain,
        (0..12).map(ModelValue::Int).collect(),
        get,
        put,
        complement,
    );

    assert!(matches!(
        result,
        Err(BridgeError::LawViolation { law: "PutGet", .. })
    ));
}
