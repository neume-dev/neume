#![allow(missing_docs)]

mod support;

use neume_cat::instances::ensemble_operad::{EnsembleOp, EnsembleOperad};
use neume_cat::operad::check_bounded_operad_laws;
use neume_cyclic::{
    BoundaryStroke, ComplementaryRole, CycleHierarchy, CycleSection, CyclicEnsemblePlan,
    CyclicModelError, DensityLevel,
};

#[test]
fn package_role_tree_uses_the_law_checked_ensemble_operad() {
    let pair = EnsembleOp::scheme("pair", ["left", "right"]).unwrap();
    let operations = [EnsembleOp::Slot, pair];
    let report = check_bounded_operad_laws::<EnsembleOperad>(&operations);
    assert!(
        report.violations.is_empty(),
        "ensemble operad law failure: {:#?}",
        report.violations
    );
    assert_eq!(
        support::role_tree().role_paths(),
        ["low.first", "low.second", "high.first", "high.second"]
    );
}

#[test]
fn hierarchy_grafting_preserves_depth_first_section_order() {
    let form = support::form();
    assert_eq!(form.total_cycles().unwrap(), 5);
    assert_eq!(
        form.ordered_sections()
            .iter()
            .map(|section| section.name())
            .collect::<Vec<_>>(),
        ["space", "flower", "release"]
    );
}

#[test]
fn exact_density_levels_reduce_before_identity_comparison() {
    assert_eq!(
        DensityLevel::new("three-halves", 6, 4).unwrap().numerator(),
        3
    );
    assert_eq!(
        DensityLevel::new("three-halves", 6, 4)
            .unwrap()
            .denominator(),
        2
    );
}

#[test]
fn role_overlap_is_rejected_with_both_owners() {
    let roles = vec![
        ComplementaryRole::new("low.first", [0, 1, 4], 0).unwrap(),
        ComplementaryRole::new("low.second", [1, 5], 1).unwrap(),
        ComplementaryRole::new("high.first", [2, 6], 2).unwrap(),
        ComplementaryRole::new("high.second", [3, 7], 3).unwrap(),
    ];
    let error = CyclicEnsemblePlan::builder(support::cycle(), support::source())
        .form(support::form())
        .roles(support::role_tree(), roles)
        .boundary(support::boundary())
        .build()
        .unwrap_err();
    assert_eq!(
        error,
        CyclicModelError::OverlappingRoles {
            phase: 1,
            first: "low.first".to_owned(),
            second: "low.second".to_owned(),
        }
    );
}

#[test]
fn role_holes_are_rejected_instead_of_silently_filled() {
    let roles = vec![
        ComplementaryRole::new("low.first", [0, 4], 0).unwrap(),
        ComplementaryRole::new("low.second", [1, 5], 1).unwrap(),
        ComplementaryRole::new("high.first", [2, 6], 2).unwrap(),
        ComplementaryRole::new("high.second", [3], 3).unwrap(),
    ];
    let error = CyclicEnsemblePlan::builder(support::cycle(), support::source())
        .form(support::form())
        .roles(support::role_tree(), roles)
        .boundary(support::boundary())
        .build()
        .unwrap_err();
    assert_eq!(
        error,
        CyclicModelError::UncoveredPhases { uncovered: vec![7] }
    );
}

#[test]
fn role_definitions_must_follow_operadic_leaf_order() {
    let mut roles = support::roles();
    roles.swap(0, 1);
    let error = CyclicEnsemblePlan::builder(support::cycle(), support::source())
        .form(support::form())
        .roles(support::role_tree(), roles)
        .boundary(support::boundary())
        .build()
        .unwrap_err();
    assert!(matches!(error, CyclicModelError::RoleOrderMismatch { .. }));
}

#[test]
fn density_that_breaks_complementarity_is_rejected() {
    let form = CycleHierarchy::sections(
        "collision",
        vec![
            CycleSection::new(
                "too dense",
                1,
                DensityLevel::new("pathological", 240, 1).unwrap(),
            )
            .unwrap(),
        ],
    )
    .unwrap();
    let error = CyclicEnsemblePlan::builder(support::cycle(), support::source())
        .form(form)
        .roles(support::role_tree(), support::roles())
        .boundary(support::boundary())
        .build()
        .unwrap_err();
    assert!(matches!(error, CyclicModelError::DensityCollision { .. }));
}

#[test]
fn pointed_cycle_requires_actual_anchor_punctuation() {
    let boundary = vec![BoundaryStroke::new("late", 4, 1, 90, 39, 9).unwrap()];
    let error = CyclicEnsemblePlan::builder(support::cycle(), support::source())
        .form(support::form())
        .roles(support::role_tree(), support::roles())
        .boundary(boundary)
        .build()
        .unwrap_err();
    assert_eq!(error, CyclicModelError::UnpunctuatedAnchor { anchor: 0 });
}
