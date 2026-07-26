//! Registry-backed checks for inventories claimed by the reference section.

use std::collections::BTreeSet;

use neume_package::ComponentKind;
use neume_panproto::structural_coverage_inventory;
use neume_pattern_transform::default_registry;

const STRUCTURAL_REFERENCE: &str = include_str!("../../../book/src/reference/structural-system.md");
const TRANSFORM_REFERENCE: &str = include_str!("../../../book/src/reference/transforms.md");

#[test]
fn reference_lists_every_public_component_kind() {
    for kind in [
        ComponentKind::Constructor,
        ComponentKind::Notation,
        ComponentKind::TypedTransform,
        ComponentKind::Analysis,
        ComponentKind::Constraint,
        ComponentKind::Policy,
        ComponentKind::Realizer,
        ComponentKind::Diagnostic,
    ] {
        let marker = format!("| `{}` |", kind.as_str());
        assert!(
            STRUCTURAL_REFERENCE.contains(&marker),
            "structural reference omits component kind {}",
            kind.as_str()
        );
    }
}

#[test]
fn reference_lists_every_registered_pattern_transform() {
    for name in default_registry().names() {
        let marker = format!("### `{name}(");
        assert!(
            TRANSFORM_REFERENCE.contains(&marker),
            "transform reference omits registered transform `{name}`"
        );
    }
}

#[test]
fn reference_schema_families_match_the_panproto_inventory() {
    let families = structural_coverage_inventory()
        .iter()
        .map(|entry| entry.family)
        .collect::<BTreeSet<_>>();
    assert_eq!(
        families,
        BTreeSet::from([
            "analysis",
            "context",
            "diagram",
            "identity",
            "package",
            "realize",
            "region",
            "transform",
        ])
    );
    for family in families {
        let displayed = if family == "realize" {
            "realization"
        } else {
            family
        };
        let marker = format!("| {displayed} |");
        assert!(
            STRUCTURAL_REFERENCE.contains(&marker),
            "structural reference omits Panproto family `{family}`"
        );
    }
}
