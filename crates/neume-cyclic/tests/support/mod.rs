#![allow(dead_code)]

use neume_cat::Operad;
use neume_cat::instances::ensemble_operad::{EnsembleOp, EnsembleOperad};
use neume_core::{CycleForm, MidiEvent, Pattern, StrokeClass};
use neume_cyclic::{
    BoundaryStroke, ComplementaryRole, CycleHierarchy, CycleSection, CyclicEnsemblePlan,
    DensityLevel,
};

pub(crate) fn cycle() -> CycleForm {
    CycleForm::new(
        120,
        vec![4, 4],
        0,
        vec![StrokeClass::Anchor, StrokeClass::Stressed],
    )
    .expect("test cycle is valid")
}

pub(crate) fn source() -> Pattern<MidiEvent> {
    Pattern::from_events(
        [60, 64, 62, 67, 65, 69, 67, 62]
            .into_iter()
            .enumerate()
            .map(|(phase, pitch)| {
                MidiEvent::new(
                    i64::try_from(phase).expect("phase fits i64") * 120,
                    90,
                    pitch,
                    92,
                    0,
                )
                .expect("test event is valid")
            }),
        "authored-cycle",
    )
}

pub(crate) fn role_tree() -> EnsembleOp {
    let pair = EnsembleOp::scheme("register_pair", ["low", "high"]).expect("outer roles are valid");
    let hands =
        EnsembleOp::scheme("interlock_pair", ["first", "second"]).expect("inner roles are valid");
    EnsembleOperad::compose(&pair, &[hands.clone(), hands])
}

pub(crate) fn roles() -> Vec<ComplementaryRole> {
    vec![
        ComplementaryRole::with_velocity_ratio("low.first", [0, 4], 0, 4, 5).unwrap(),
        ComplementaryRole::with_velocity_ratio("low.second", [1, 5], 1, 4, 5).unwrap(),
        ComplementaryRole::new("high.first", [2, 6], 2).unwrap(),
        ComplementaryRole::new("high.second", [3, 7], 3).unwrap(),
    ]
}

pub(crate) fn boundary() -> Vec<BoundaryStroke> {
    vec![
        BoundaryStroke::new("cycle_anchor", 0, 2, 108, 36, 9).unwrap(),
        BoundaryStroke::new("half_cycle", 4, 1, 82, 39, 9).unwrap(),
    ]
}

pub(crate) fn form() -> CycleHierarchy {
    let opening = CycleHierarchy::sections(
        "opening",
        vec![CycleSection::new("space", 2, DensityLevel::new("half", 1, 2).unwrap()).unwrap()],
    )
    .unwrap();
    let center = CycleHierarchy::sections(
        "center",
        vec![CycleSection::new("flower", 2, DensityLevel::one()).unwrap()],
    )
    .unwrap();
    let return_ = CycleHierarchy::sections(
        "return",
        vec![CycleSection::new("release", 1, DensityLevel::new("half", 1, 2).unwrap()).unwrap()],
    )
    .unwrap();
    CycleHierarchy::branch("five-cycle arc", vec![opening, center, return_]).unwrap()
}

pub(crate) fn plan() -> CyclicEnsemblePlan {
    CyclicEnsemblePlan::builder(cycle(), source())
        .form(form())
        .roles(role_tree(), roles())
        .boundary(boundary())
        .build()
        .expect("test plan is valid")
}
