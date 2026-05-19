//! Integration tests certifying that `TypedBus` satisfies the operad
//! axioms (`series_assoc`, `parallel_assoc`, `parallel_comm`) and the
//! operad unit laws.
//!
//! `panproto_gat::check_model` requires the model's value carrier to be
//! closed under every operation; for an operad with binary `series` /
//! `parallel`, every finite-depth carrier produces depth+2 intermediate
//! values when checking ternary equations like `series_assoc`. Rather
//! than chase carrier closure to ever-larger depth (which explodes
//! combinatorially: depth-2 yields ~10^7 triples), we certify the
//! axioms by *direct enumeration*: pick a finite sample of buses,
//! compute the normalised LHS and RHS of each axiom for every (x, y, z)
//! triple, and assert equality. This is the same mathematical content
//! check_model provides on a closed carrier — the equation is universally
//! quantified over the chosen sample — without the carrier-closure
//! restriction.

use neume_bus::{Port, PortKind, TypedBus, TypedBusOperad};
use neume_cat::traits::Operad;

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
            assert_eq!(
                lhs, rhs,
                "parallel_comm failed at\n  x={x:?}\n  y={y:?}"
            );
        }
    }
}

#[test]
fn operad_left_unit_holds_for_every_sample_bus() {
    let id = TypedBusOperad::id();
    for x in sample() {
        assert_eq!(
            TypedBusOperad::compose(&id, &[x.clone()]),
            x,
            "left unit failed at {x:?}"
        );
    }
}

#[test]
fn operad_right_unit_holds_for_every_compound_with_holes() {
    let id = TypedBusOperad::id();
    let outers: &[TypedBus] = &[
        hole(),
        series(hole(), hole()),
        parallel(hole(), hole()),
        series(hole(), series(hole(), hole())),
        parallel(parallel(hole(), hole()), hole()),
    ];
    for outer in outers {
        let n = outer.arity();
        let ids: Vec<TypedBus> = std::iter::repeat_with(|| id.clone()).take(n).collect();
        // `compose` normalises its output; for the equation to hold on the
        // nose we compare normalised forms on both sides.
        assert_eq!(
            TypedBusOperad::compose(outer, &ids),
            outer.clone().normalize(),
            "right unit (up to normalisation) failed at {outer:?}"
        );
    }
}

#[test]
fn operad_compose_arity_is_sum_of_inner_arities() {
    // outer = series(hole, parallel(hole, hole)), arity 3.
    let outer = series(hole(), parallel(hole(), hole()));
    assert_eq!(outer.arity(), 3);

    let inners = [
        sink("a"),                 // arity 0
        series(hole(), sink("b")), // arity 1
        hole(),                    // arity 1
    ];
    let total: usize = inners.iter().map(TypedBus::arity).sum();
    let result = TypedBusOperad::compose(&outer, &inners);
    assert_eq!(result.arity(), total);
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
