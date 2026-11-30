//! Bounded evidence for the `TypedBus` colored operad and its separate
//! normalization algebra.
//!
//! Colored-operad laws are checked by the shared exhaustive checker on the
//! declared bounded color and operation slices. `Series` associativity and
//! commutative `Parallel` normalization are different algebraic claims; the
//! direct enumerations below test those claims without calling them operad
//! laws.

use neume_bus::{Port, PortKind, TypedBus, TypedBusOperad};
use neume_cat::ColoredOperad;
use neume_cat::operad::check_bounded_colored_operad_laws;

fn hole() -> TypedBus {
    TypedBus::Hole {
        kind: PortKind::Midi,
    }
}

fn sink(name: &str) -> TypedBus {
    TypedBus::Sink {
        name: name.into(),
        kind: PortKind::Midi,
    }
}

fn series(a: TypedBus, b: TypedBus) -> TypedBus {
    TypedBus::Series {
        left: Box::new(a),
        right: Box::new(b),
    }
}

fn parallel(a: TypedBus, b: TypedBus) -> TypedBus {
    TypedBus::Parallel {
        left: Box::new(a),
        right: Box::new(b),
    }
}

/// Sample of buses spanning every structural shape relevant to the axioms.
/// 7 elements: 1 hole, 3 sinks, 2 compound buses (a series and a parallel),
/// 1 compound bus combining both.
fn sample() -> Vec<TypedBus> {
    vec![
        hole(),
        sink("a"),
        sink("b"),
        sink("c"),
        series(sink("a"), sink("b")),
        parallel(sink("a"), sink("b")),
        series(parallel(sink("a"), sink("b")), sink("c")),
    ]
}

fn colored_operations() -> Vec<TypedBus> {
    vec![
        TypedBusOperad::identity(&PortKind::Midi),
        TypedBusOperad::identity(&PortKind::Audio),
        sink("midi-a"),
        TypedBus::Sink {
            name: "audio-a".into(),
            kind: PortKind::Audio,
        },
        series(hole(), hole()),
        parallel(
            TypedBus::Hole {
                kind: PortKind::Audio,
            },
            TypedBus::Hole {
                kind: PortKind::Audio,
            },
        ),
    ]
}

#[test]
fn colored_operad_laws_hold_on_declared_midi_audio_slice() {
    let report = check_bounded_colored_operad_laws::<TypedBusOperad>(
        &[PortKind::Midi, PortKind::Audio],
        &colored_operations(),
    );
    assert!(
        report.is_success(),
        "typed bus colored-operad violations: {:#?}",
        report.violations
    );
    assert!(report.checked_assignments > 1_000);
}

#[test]
fn series_associativity_holds_on_full_triple_sample() {
    // 7^3 = 343 triples. Each one's LHS and RHS computed and compared
    // after normalisation. A failure points at the exact (x, y, z).
    for x in sample() {
        for y in sample() {
            for z in sample() {
                let lhs = series(series(x.clone(), y.clone()), z.clone()).normalize();
                let rhs = series(x.clone(), series(y.clone(), z.clone())).normalize();
                assert_eq!(
                    lhs, rhs,
                    "series_assoc failed at\n  x={x:?}\n  y={y:?}\n  z={z:?}"
                );
            }
        }
    }
}

#[test]
fn parallel_associativity_holds_on_full_triple_sample() {
    for x in sample() {
        for y in sample() {
            for z in sample() {
                let lhs = parallel(parallel(x.clone(), y.clone()), z.clone()).normalize();
                let rhs = parallel(x.clone(), parallel(y.clone(), z.clone())).normalize();
                assert_eq!(
                    lhs, rhs,
                    "parallel_assoc failed at\n  x={x:?}\n  y={y:?}\n  z={z:?}"
                );
            }
        }
    }
}

#[test]
fn parallel_commutativity_holds_on_full_pair_sample() {
    for x in sample() {
        for y in sample() {
            let lhs = parallel(x.clone(), y.clone()).normalize();
            let rhs = parallel(y.clone(), x.clone()).normalize();
            assert_eq!(lhs, rhs, "parallel_comm failed at\n  x={x:?}\n  y={y:?}");
        }
    }
}

#[test]
fn colored_operad_left_unit_holds_for_every_sample_bus() {
    for x in sample() {
        let id = TypedBusOperad::identity(x.output_kind());
        assert_eq!(
            TypedBusOperad::compose(&id, std::slice::from_ref(&x)),
            Some(x.clone()),
            "left unit failed at {x:?}"
        );
    }
}

#[test]
fn colored_operad_right_unit_uses_each_hole_color() {
    let outers: &[TypedBus] = &[
        hole(),
        series(hole(), hole()),
        parallel(hole(), hole()),
        series(hole(), series(hole(), hole())),
        parallel(parallel(hole(), hole()), hole()),
    ];
    for outer in outers {
        let ids = outer
            .input_profile()
            .iter()
            .map(TypedBusOperad::identity)
            .collect::<Vec<_>>();
        assert_eq!(
            TypedBusOperad::compose(outer, &ids),
            Some(outer.clone()),
            "right unit failed at {outer:?}"
        );
    }
}

#[test]
fn colored_operad_compose_arity_is_sum_of_inner_arities() {
    // outer = series(hole, parallel(hole, hole)), arity 3.
    let outer = series(hole(), parallel(hole(), hole()));
    assert_eq!(outer.arity(), 3);

    let inners = [
        sink("a"),                 // arity 0
        series(hole(), sink("b")), // arity 1
        hole(),                    // arity 1
    ];
    let total: usize = inners.iter().map(TypedBus::arity).sum();
    let result = TypedBusOperad::compose(&outer, &inners).unwrap();
    assert_eq!(result.arity(), total);
}

#[test]
fn colored_operad_rejects_wrong_arity_and_wrong_color() {
    let outer = series(hole(), hole());
    assert_eq!(TypedBusOperad::compose(&outer, &[sink("one")]), None);
    assert_eq!(
        TypedBusOperad::compose(
            &outer,
            &[
                sink("midi"),
                TypedBus::Sink {
                    name: "audio".into(),
                    kind: PortKind::Audio,
                },
            ],
        ),
        None
    );
}

#[test]
fn port_kind_compatibility_is_reflexive() {
    let kinds = [PortKind::Midi, PortKind::Osc, PortKind::Cv, PortKind::Audio];
    for k in &kinds {
        assert!(k.compatible_with(k));
    }
    let mpe = PortKind::Custom("mpe".into());
    assert!(mpe.compatible_with(&mpe));
}

#[test]
fn port_construction_is_round_trippable_through_serde() {
    let port = Port::new("sidechain", PortKind::Audio);
    let json = serde_json::to_string(&port).unwrap();
    let port2: Port = serde_json::from_str(&json).unwrap();
    assert_eq!(port, port2);
}
