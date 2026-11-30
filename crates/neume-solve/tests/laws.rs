//! Cross-module soundness, monotonicity, and completeness laws.

use std::collections::BTreeSet;

use neume_core::{HarmonicContext, RhythmicContext, Ticks};
use neume_solve::{
    AllDifferent, Assignment, ConstraintInstance, Dom, DomStore, Element, FieldKind,
    InDomainAtTick, LinearInterval, PatternTemplate, Propagator, ScoreCsp, Slot, SlotValue,
    TableWindow, VarId, VarSpec, VoiceTemplate,
};
use proptest::prelude::*;

fn enumerate_relation(
    store: &DomStore,
    scope: &[VarId],
    predicate: &dyn Fn(&Assignment) -> bool,
) -> Vec<Assignment> {
    fn visit(
        store: &DomStore,
        scope: &[VarId],
        index: usize,
        current: &mut Assignment,
        predicate: &dyn Fn(&Assignment) -> bool,
        out: &mut Vec<Assignment>,
    ) {
        if index == scope.len() {
            if predicate(current) {
                out.push(current.clone());
            }
            return;
        }
        let var = scope[index];
        for value in store.domain(var).iter() {
            current.insert(var, value);
            visit(store, scope, index + 1, current, predicate, out);
        }
        current.remove(&var);
    }

    let mut out = Vec::new();
    visit(store, scope, 0, &mut Assignment::new(), predicate, &mut out);
    out
}

fn assert_sound_pruning(prop: &dyn Propagator, original: &DomStore) {
    let solutions = enumerate_relation(original, prop.scope(), &|assignment| {
        prop.is_satisfied(assignment)
    });
    let mut pruned = original.clone();
    let result = prop.prune(&mut pruned);
    for var in prop.scope() {
        let before = original.domain(*var).iter().collect::<BTreeSet<_>>();
        let after = pruned.domain(*var).iter().collect::<BTreeSet<_>>();
        assert!(after.is_subset(&before), "pruning must be monotone");
        for removed in before.difference(&after) {
            assert!(
                !solutions
                    .iter()
                    .any(|assignment| assignment.get(var) == Some(removed)),
                "{prop_id} removed supported {var}={removed}",
                prop_id = prop.schema().id
            );
        }
    }
    if result.is_err() {
        assert!(
            solutions.is_empty(),
            "inconsistency requires an empty relation"
        );
    }
}

proptest! {
    #[test]
    fn propagator_soundness_all_different(
        first in proptest::collection::btree_set(0_u16..6, 1..6),
        second in proptest::collection::btree_set(0_u16..6, 1..6),
        third in proptest::collection::btree_set(0_u16..6, 1..6),
    ) {
        let store = DomStore::new(vec![
            Dom::from_values(first),
            Dom::from_values(second),
            Dom::from_values(third),
        ]);
        let prop = AllDifferent::new(vec![VarId(0), VarId(1), VarId(2)]);
        assert_sound_pruning(&prop, &store);
    }

    #[test]
    fn propagator_soundness_linear_interval(
        left in proptest::collection::btree_set(48_u16..61, 1..8),
        right in proptest::collection::btree_set(48_u16..73, 1..8),
        lo in 0_u16..12,
        width in 0_u16..8,
    ) {
        let store = DomStore::new(vec![
            Dom::from_values(left),
            Dom::from_values(right),
        ]);
        let prop = LinearInterval::absolute(
            VarId(0),
            VarId(1),
            lo,
            lo.saturating_add(width),
        );
        assert_sound_pruning(&prop, &store);
    }

    #[test]
    fn propagator_soundness_element(
        degrees in proptest::collection::btree_set(0_u16..10, 1..10),
        pitches in proptest::collection::btree_set(48_u16..73, 1..12),
        table in proptest::collection::vec(48_u16..73, 1..10),
    ) {
        let store = DomStore::new(vec![
            Dom::from_values(degrees),
            Dom::from_values(pitches),
        ]);
        let prop = Element::new(VarId(0), VarId(1), table);
        assert_sound_pruning(&prop, &store);
    }

    #[test]
    fn propagator_soundness_table_window(
        first in proptest::collection::btree_set(0_u16..5, 1..5),
        second in proptest::collection::btree_set(0_u16..5, 1..5),
        parity in 0_u16..2,
    ) {
        let store = DomStore::new(vec![
            Dom::from_values(first.iter().copied()),
            Dom::from_values(second.iter().copied()),
        ]);
        let allowed = first
            .iter()
            .flat_map(|left| {
                second
                    .iter()
                    .filter(move |right| (*left + **right) % 2 == parity)
                    .map(move |right| vec![*left, *right])
            })
            .collect();
        let prop = TableWindow::from_allowed(vec![VarId(0), VarId(1)], allowed);
        assert_sound_pruning(&prop, &store);
    }

    #[test]
    fn propagator_soundness_in_domain_at_tick(
        pitches in proptest::collection::btree_set(0_u16..128, 1..24),
        pcs in proptest::collection::btree_set(0_u8..12, 0..12),
    ) {
        let store = DomStore::new(vec![Dom::from_values(pitches)]);
        let context = PitchSet {
            pcs: pcs.into_iter().collect(),
        };
        let prop = InDomainAtTick::new(
            VarId(0),
            Ticks::from(0),
            0,
            10,
            &context,
        );
        assert_sound_pruning(&prop, &store);
    }

    #[test]
    fn completeness_matches_generate_and_test(
        first in proptest::collection::btree_set(60_u16..66, 1..6),
        second in proptest::collection::btree_set(60_u16..70, 1..6),
        max_interval in 0_u16..8,
    ) {
        let template = two_pitch_template(first.iter().copied(), second.iter().copied());
        let mut csp = ScoreCsp::from_template(&template, &Chromatic, &FlatRhythm).unwrap();
        let posted = csp.post(ConstraintInstance::LinearInterval {
            left: VarId(0),
            right: VarId(1),
            min: 0,
            max: max_interval as i16,
            absolute: true,
        });
        if posted.is_err() {
            // Root propagation may prove the relation empty immediately.
            let oracle_has_solution = first.iter().any(|left| {
                second.iter().any(|right| left.abs_diff(*right) <= max_interval)
            });
            prop_assert!(!oracle_has_solution);
        } else {
            let solved = csp.solve().collect::<BTreeSet<_>>();
            let oracle = csp
                .enumerate_solutions(usize::MAX)
                .into_iter()
                .collect::<BTreeSet<_>>();
            prop_assert_eq!(solved, oracle);
        }
    }
}

#[test]
fn propagator_soundness_element_and_table() {
    let element_store = DomStore::new(vec![
        Dom::from_values([0, 1, 2, 3]),
        Dom::from_values([60, 62, 64, 65, 67]),
    ]);
    let element = Element::new(VarId(0), VarId(1), vec![60, 62, 64, 65]);
    assert_sound_pruning(&element, &element_store);

    let table_store = DomStore::new(vec![
        Dom::from_values([0, 1, 2]),
        Dom::from_values([0, 1, 2]),
        Dom::from_values([0, 1, 2]),
    ]);
    let allowed = (0_u16..3)
        .flat_map(|a| {
            (0_u16..3).flat_map(move |b| {
                (0_u16..3)
                    .filter(move |c| (a + b + c) % 2 == 0)
                    .map(move |c| vec![a, b, c])
            })
        })
        .collect();
    let table = TableWindow::from_allowed(vec![VarId(0), VarId(1), VarId(2)], allowed);
    assert_sound_pruning(&table, &table_store);
}

#[test]
fn twelve_tone_carrier_prunes_a_fixed_pitch_class_from_every_peer() {
    let mut store = DomStore::new((0..12).map(|_| Dom::from_values(0_u16..12)).collect());
    store.assign(VarId(0), 0);
    let relation = AllDifferent::pitch_classes_12((0..12).map(VarId).collect());
    relation.prune(&mut store).unwrap();
    assert_eq!(store.domain(VarId(0)).is_singleton(), Some(0));
    assert!((1..12).all(|index| !store.domain(VarId(index)).contains(0)));
}

#[test]
fn propagator_soundness_harmonic_membership() {
    let original = DomStore::new(vec![Dom::from_values(48_u16..73)]);
    let context = PitchSet {
        pcs: vec![0, 4, 7, 11],
    };
    let membership = InDomainAtTick::new(VarId(0), Ticks::from(0), 4, 5, &context);
    assert_sound_pruning(&membership, &original);
}

#[test]
fn piecewise_harmonic_context_seeds_score_domains() {
    let context = PiecewisePitchSet {
        changes: vec![
            (Ticks::from(0), 0, vec![0, 4, 7, 11]),
            (Ticks::from(480), 2, vec![0, 2, 5, 9]),
        ],
    };
    let template = PatternTemplate::new(
        "timeline-seed",
        vec![VoiceTemplate::new(
            "voice",
            vec![
                Slot::new(
                    Ticks::from(0),
                    SlotValue::Var(VarId(0)),
                    SlotValue::Fixed(0),
                    SlotValue::Fixed(100),
                ),
                Slot::new(
                    Ticks::from(480),
                    SlotValue::Var(VarId(1)),
                    SlotValue::Fixed(0),
                    SlotValue::Fixed(100),
                ),
            ],
        )],
        vec![
            VarSpec::new(VarId(0), FieldKind::Pitch, [60, 61, 64, 67]),
            VarSpec::new(VarId(1), FieldKind::Pitch, [60, 62, 65, 69]),
        ],
        vec![Ticks::from(480)],
    );
    let csp = ScoreCsp::from_template(&template, &context, &FlatRhythm).unwrap();
    assert_eq!(
        csp.domains().domain(VarId(0)).iter().collect::<Vec<_>>(),
        vec![60, 64, 67]
    );
    assert_eq!(
        csp.domains().domain(VarId(1)).iter().collect::<Vec<_>>(),
        vec![60, 62, 65, 69]
    );
}

fn two_pitch_template(
    first: impl IntoIterator<Item = u16>,
    second: impl IntoIterator<Item = u16>,
) -> PatternTemplate {
    PatternTemplate::new(
        "pair",
        vec![VoiceTemplate::new(
            "voice",
            vec![
                Slot::new(
                    Ticks::from(0),
                    SlotValue::Var(VarId(0)),
                    SlotValue::Fixed(0),
                    SlotValue::Fixed(100),
                ),
                Slot::new(
                    Ticks::from(480),
                    SlotValue::Var(VarId(1)),
                    SlotValue::Fixed(0),
                    SlotValue::Fixed(100),
                ),
            ],
        )],
        vec![
            VarSpec::new(VarId(0), FieldKind::Pitch, first),
            VarSpec::new(VarId(1), FieldKind::Pitch, second),
        ],
        vec![Ticks::from(480)],
    )
}

struct Chromatic;

impl HarmonicContext for Chromatic {
    fn name(&self) -> &'static str {
        "chromatic"
    }

    fn pitch_classes_at(&self, _tick: Ticks) -> Vec<u8> {
        (0..12).collect()
    }

    fn root_at(&self, _tick: Ticks) -> u8 {
        0
    }
}

struct PitchSet {
    pcs: Vec<u8>,
}

impl HarmonicContext for PitchSet {
    fn name(&self) -> &'static str {
        "pitch-set"
    }

    fn pitch_classes_at(&self, _tick: Ticks) -> Vec<u8> {
        self.pcs.clone()
    }

    fn root_at(&self, _tick: Ticks) -> u8 {
        self.pcs.first().copied().unwrap_or(0)
    }
}

struct PiecewisePitchSet {
    changes: Vec<(Ticks, u8, Vec<u8>)>,
}

impl PiecewisePitchSet {
    fn change_at(&self, tick: Ticks) -> &(Ticks, u8, Vec<u8>) {
        self.changes
            .iter()
            .rev()
            .find(|(start, _, _)| *start <= tick)
            .unwrap_or(&self.changes[0])
    }
}

impl HarmonicContext for PiecewisePitchSet {
    fn name(&self) -> &'static str {
        "piecewise-pitch-set"
    }

    fn pitch_classes_at(&self, tick: Ticks) -> Vec<u8> {
        self.change_at(tick).2.clone()
    }

    fn root_at(&self, tick: Ticks) -> u8 {
        self.change_at(tick).1
    }
}

struct FlatRhythm;

impl RhythmicContext for FlatRhythm {
    fn name(&self) -> &'static str {
        "flat"
    }

    fn strong_positions(&self, _start_tick: Ticks, _end_tick: Ticks) -> Vec<Ticks> {
        Vec::new()
    }

    fn weak_positions(&self, _start_tick: Ticks, _end_tick: Ticks) -> Vec<Ticks> {
        Vec::new()
    }

    fn metric_weight(&self, _tick: Ticks) -> f64 {
        0.5
    }
}
