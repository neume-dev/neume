//! The theory of dynamic-mark timelines as a commutative monoid on a
//! sorted multiset of marks.
//!
//! Sorts: `Marks`.
//! Operations: `empty : Marks`, `union : (Marks, Marks) -> Marks`.
//! Equations: monoid laws + commutativity (a dynamic timeline is the
//! multiset of its marks; insertion order does not matter because the
//! [`neume_core::DynamicTimeline`] sorts by tick at construction).
//!
//! This makes `Marks` a free commutative monoid on `(Tick, Dynamic)`
//! pairs — equivalently the natural-number-valued counting measure
//! over the discrete set `Tick × Dynamic` (every multiset is finite).

use panproto_gat::{Equation, Operation, Sort, SortExpr, Term, Theory};

/// Sort name for the dynamic-marks carrier.
pub const MARKS: &str = "Marks";

/// Operation name for the empty timeline.
pub const EMPTY_OP: &str = "empty";

/// Operation name for the union (multiset sum).
pub const UNION_OP: &str = "union";

/// Build the canonical DynamicTimeline theory.
#[must_use]
pub fn theory() -> Theory {
    let marks = SortExpr::app(MARKS, Vec::new());
    let sorts = vec![Sort::simple(MARKS)];
    let ops = vec![
        Operation::nullary(EMPTY_OP, marks.clone()),
        Operation::new(
            UNION_OP,
            vec![("a".into(), marks.clone()), ("b".into(), marks.clone())],
            marks.clone(),
        ),
    ];

    let empty = || Term::app(EMPTY_OP, vec![]);
    let union = |a: Term, b: Term| Term::app(UNION_OP, vec![a, b]);
    let x = || Term::var("x");
    let y = || Term::var("y");
    let z = || Term::var("z");

    let eqs = vec![
        Equation::new("left_identity", union(empty(), x()), x()),
        Equation::new("right_identity", union(x(), empty()), x()),
        Equation::new(
            "associativity",
            union(union(x(), y()), z()),
            union(x(), union(y(), z())),
        ),
        Equation::new("commutativity", union(x(), y()), union(y(), x())),
    ];

    Theory::new("DynamicTimeline", sorts, ops, eqs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dynamics_theory_has_expected_shape() {
        let th = theory();
        assert_eq!(&*th.name, "DynamicTimeline");
        assert!(th.has_sort(MARKS));
        assert!(th.has_op(EMPTY_OP));
        assert!(th.has_op(UNION_OP));
        let names: Vec<&str> = th.eqs.iter().map(|e| e.name.as_ref()).collect();
        for ax in [
            "left_identity",
            "right_identity",
            "associativity",
            "commutativity",
        ] {
            assert!(names.contains(&ax), "missing axiom: {ax}");
        }
    }
}
