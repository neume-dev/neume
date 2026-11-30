#![allow(missing_docs)]

mod support;

use std::collections::{BTreeMap, BTreeSet};

use neume_core::Event;
use neume_cyclic::{
    CyclicRealizationError, cyclic_context_with_capacity, realize, realize_in_context,
};

#[test]
fn realizes_all_roles_and_boundaries_as_one_correspondence() {
    let plan = support::plan();
    let realized = realize(&plan, 0xC1C1_E123).unwrap();

    assert_eq!(realized.role_patterns().len(), 4);
    assert_eq!(
        realized
            .role_patterns()
            .iter()
            .map(|(name, pattern)| (name.as_str(), pattern.len()))
            .collect::<Vec<_>>(),
        [
            ("low.first", 7),
            ("low.second", 7),
            ("high.first", 7),
            ("high.second", 7),
        ]
    );
    assert_eq!(realized.punctuation().len(), 10);
    assert_eq!(realized.combined().len(), 38);
    assert_eq!(realized.structural().assignments().len(), 6);
    assert_eq!(realized.structural().correspondence().branches().len(), 6);
    assert_eq!(
        realized
            .structural()
            .correspondence()
            .source_entities()
            .len(),
        2
    );
    assert_eq!(
        realized
            .structural()
            .correspondence()
            .target_entities()
            .len(),
        6
    );
}

#[test]
fn complementarity_survives_every_declared_density_section() {
    let realized = realize(&support::plan(), 99).unwrap();
    let mut by_tick = BTreeMap::<i64, Vec<&str>>::new();
    for (name, pattern) in realized.role_patterns() {
        for event in pattern.events() {
            by_tick
                .entry(event.start_tick())
                .or_default()
                .push(name.as_str());
        }
    }
    assert!(
        by_tick.values().all(|owners| owners.len() == 1),
        "role collision at {by_tick:?}"
    );

    let cycle_ticks = support::cycle().cycle_ticks();
    let counts = realized
        .role_patterns()
        .iter()
        .flat_map(|(_, pattern)| pattern.events())
        .fold(BTreeMap::<i64, usize>::new(), |mut counts, event| {
            *counts.entry(event.start_tick() / cycle_ticks).or_default() += 1;
            counts
        });
    assert_eq!(counts.into_values().collect::<Vec<_>>(), [4, 4, 8, 8, 4]);
}

#[test]
fn punctuation_keeps_the_pointed_anchor_in_every_cycle() {
    let plan = support::plan();
    let realized = realize(&plan, 100).unwrap();
    let cycle_ticks = plan.cycle().cycle_ticks();
    let anchor_starts = realized
        .punctuation()
        .events()
        .iter()
        .filter(|event| event.pitch() == 36)
        .map(Event::start_tick)
        .collect::<BTreeSet<_>>();
    assert_eq!(
        anchor_starts,
        (0_i64..5).map(|cycle| cycle * cycle_ticks).collect()
    );
}

#[test]
fn insufficient_global_ensemble_capacity_fails_before_rendering() {
    let plan = support::plan();
    let context = cyclic_context_with_capacity(&plan, 101, 5).unwrap();
    let error = realize_in_context(&plan, context).unwrap_err();
    assert!(matches!(
        error,
        CyclicRealizationError::Realization(
            neume_realize::RealizationError::CandidateExceedsCapabilities
        )
    ));
}
