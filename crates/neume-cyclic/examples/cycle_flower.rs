//! Lower-level Rust construction of a complete cyclic density arc.
//!
//! Composers should start with the package language example at
//! `examples/book/cyclic-interlocking/cycle-flower.neu`. This Rust example
//! demonstrates direct library construction for package and target authors.

use neume_cat::Operad;
use neume_cat::instances::ensemble_operad::{EnsembleOp, EnsembleOperad};
use neume_core::{CycleForm, MidiEvent, Pattern, StrokeClass};
use neume_cyclic::{
    BoundaryStroke, ComplementaryRole, CycleHierarchy, CycleSection, CyclicEnsemblePlan,
    DensityLevel, realize,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cycle = CycleForm::new(
        120,
        vec![4, 4],
        0,
        vec![StrokeClass::Anchor, StrokeClass::Stressed],
    )?;
    let source = Pattern::from_events(
        [60, 64, 62, 67, 65, 69, 67, 62]
            .into_iter()
            .enumerate()
            .map(|(phase, pitch)| MidiEvent::new(i64::from(phase as u32) * 120, 90, pitch, 92, 0))
            .collect::<Result<Vec<_>, _>>()?,
        "composed-cycle",
    );

    let opening = CycleHierarchy::sections(
        "opening",
        vec![CycleSection::new(
            "breathing room",
            2,
            DensityLevel::new("half", 1, 2)?,
        )?],
    )?;
    let center = CycleHierarchy::sections(
        "center",
        vec![CycleSection::new("full flower", 2, DensityLevel::one())?],
    )?;
    let return_ = CycleHierarchy::sections(
        "return",
        vec![CycleSection::new(
            "release",
            1,
            DensityLevel::new("half", 1, 2)?,
        )?],
    )?;
    let form = CycleHierarchy::branch("five-cycle arc", vec![opening, center, return_])?;

    let register_pair = EnsembleOp::scheme("register_pair", ["low", "high"])?;
    let interlock_pair = EnsembleOp::scheme("interlock_pair", ["first", "second"])?;
    let role_tree =
        EnsembleOperad::compose(&register_pair, &[interlock_pair.clone(), interlock_pair]);
    let plan = CyclicEnsemblePlan::builder(cycle, source)
        .form(form)
        .roles(
            role_tree,
            vec![
                ComplementaryRole::with_velocity_ratio("low.first", [0, 4], 0, 4, 5)?,
                ComplementaryRole::with_velocity_ratio("low.second", [1, 5], 1, 4, 5)?,
                ComplementaryRole::new("high.first", [2, 6], 2)?,
                ComplementaryRole::new("high.second", [3, 7], 3)?,
            ],
        )
        .boundary(vec![
            BoundaryStroke::new("cycle_anchor", 0, 2, 108, 36, 9)?,
            BoundaryStroke::new("half_cycle", 4, 1, 82, 39, 9)?,
        ])
        .build()?;

    let realization = realize(&plan, 0xC1C1_E123)?;
    println!(
        "{} cycles -> {} complementary events + {} boundary events",
        plan.form().total_cycles()?,
        realization
            .role_patterns()
            .iter()
            .map(|(_, pattern)| pattern.len())
            .sum::<usize>(),
        realization.punctuation().len()
    );
    for (name, pattern) in realization.role_patterns() {
        let phases = pattern
            .events()
            .iter()
            .map(|event| plan.cycle().phase_of(event.start_tick()))
            .collect::<Vec<_>>();
        println!("{name:>11}: {phases:?}");
    }
    println!(
        "correspondence {} branches from 2 abstract sources to {} concrete roles",
        realization.structural().correspondence().branches().len(),
        realization.structural().assignments().len()
    );
    Ok(())
}
