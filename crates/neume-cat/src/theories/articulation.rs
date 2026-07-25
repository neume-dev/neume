//! The theory of event decorations: a free monoid on articulations.
//!
//! Sorts: `Decoration`.
//! Operations: `empty : Decoration`, `append : (Decoration, Decoration)
//! -> Decoration`.
//! Equations: monoid laws (left identity, right identity, associativity).
//!
//! The carrier is [`neume_core::EventDecoration`]; `append` is
//! [`neume_core::EventDecoration::append`]. The "notation hint" field
//! is right-biased (last write wins), so the resulting algebra is a
//! monoid in the `Vec<Articulation> × Last<NotationHint>` product:  //! both components are monoids, hence so is the product.
//! both components are monoids, hence so is the product.

use panproto_gat::{Equation, Operation, Sort, SortExpr, Term, Theory};

/// Sort name for the decoration carrier.
pub const DECORATION: &str = "Decoration";

/// Operation name for the identity decoration.
pub const EMPTY_OP: &str = "empty";

/// Operation name for the append (free-monoid binary op).
pub const APPEND_OP: &str = "append";

/// Build the canonical EventDecoration theory.
#[must_use]
pub fn theory() -> Theory {
    let decoration = SortExpr::app(DECORATION, Vec::new());
    let sorts = vec![Sort::simple(DECORATION)];
    let ops = vec![
        Operation::nullary(EMPTY_OP, decoration.clone()),
        Operation::new(
            APPEND_OP,
            vec![
                ("a".into(), decoration.clone()),
                ("b".into(), decoration.clone()),
            ],
            decoration.clone(),
        ),
    ];

    let empty = || Term::app(EMPTY_OP, vec![]);
    let app = |a: Term, b: Term| Term::app(APPEND_OP, vec![a, b]);
    let x = || Term::var("x");
    let y = || Term::var("y");
    let z = || Term::var("z");

    let eqs = vec![
        Equation::new("left_identity", app(empty(), x()), x()),
        Equation::new("right_identity", app(x(), empty()), x()),
        Equation::new(
            "associativity",
            app(app(x(), y()), z()),
            app(x(), app(y(), z())),
        ),
    ];

    Theory::new("EventDecoration", sorts, ops, eqs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn articulation_theory_has_expected_shape() {
        let th = theory();
        assert_eq!(&*th.name, "EventDecoration");
        assert!(th.has_sort(DECORATION));
        assert!(th.has_op(EMPTY_OP));
        assert!(th.has_op(APPEND_OP));
        let names: Vec<&str> = th.eqs.iter().map(|e| e.name.as_ref()).collect();
        for ax in ["left_identity", "right_identity", "associativity"] {
            assert!(names.contains(&ax), "missing axiom: {ax}");
        }
    }
}
