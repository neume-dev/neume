//! The theory of piecewise-constant meter/tempo timelines.
//!
//! Sorts: `Timeline`, `Segment`, `Tick`, `Meter`, `BPM`.
//! Operations: `empty : Timeline`, `compose : (Timeline, Timeline) -> Timeline`.
//! Equations: `compose` is associative and has `empty` as two-sided
//! identity (partial, only when the two timelines are range-disjoint;
//! the partiality is enforced on the model side, not as a Theory
//! equation, since panproto-gat equations are unconditional).
//!
//! See [`neume_core::TimelineMeter`] for the carrier and the
//! [musical architecture record](https://github.com/neume-lang/neume/blob/main/docs/architecture/generalized-musical-architecture.md)
//! for the design context.

use panproto_gat::{Equation, Operation, Sort, SortExpr, Term, Theory};

/// Sort name for the timeline carrier.
pub const TIMELINE: &str = "Timeline";

/// Operation name for the empty timeline.
pub const EMPTY_OP: &str = "empty";

/// Operation name for timeline composition (disjoint union).
pub const COMPOSE_OP: &str = "compose";

/// Build the canonical TimelineMeter theory.
#[must_use]
pub fn theory() -> Theory {
    let timeline = SortExpr::app(TIMELINE, Vec::new());
    let sorts = vec![Sort::simple(TIMELINE)];
    let ops = vec![
        Operation::nullary(EMPTY_OP, timeline.clone()),
        Operation::new(
            COMPOSE_OP,
            vec![
                ("a".into(), timeline.clone()),
                ("b".into(), timeline.clone()),
            ],
            timeline.clone(),
        ),
    ];

    let empty = || Term::app(EMPTY_OP, vec![]);
    let cmp = |a: Term, b: Term| Term::app(COMPOSE_OP, vec![a, b]);
    let x = || Term::var("x");
    let y = || Term::var("y");
    let z = || Term::var("z");

    let eqs = vec![
        Equation::new("left_identity", cmp(empty(), x()), x()),
        Equation::new("right_identity", cmp(x(), empty()), x()),
        Equation::new(
            "associativity",
            cmp(cmp(x(), y()), z()),
            cmp(x(), cmp(y(), z())),
        ),
    ];

    Theory::new("TimelineMeter", sorts, ops, eqs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timeline_theory_has_expected_shape() {
        let th = theory();
        assert_eq!(&*th.name, "TimelineMeter");
        assert!(th.has_sort(TIMELINE));
        assert!(th.has_op(EMPTY_OP));
        assert!(th.has_op(COMPOSE_OP));
        let names: Vec<&str> = th.eqs.iter().map(|e| e.name.as_ref()).collect();
        for ax in ["left_identity", "right_identity", "associativity"] {
            assert!(names.contains(&ax), "missing axiom: {ax}");
        }
    }
}
