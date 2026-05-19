//! The theory of groups as a [`panproto_gat::Theory`].
//!
//! Sorts: `Carrier`.
//! Operations: `identity : Carrier`, `op : (Carrier, Carrier) -> Carrier`,
//! `inverse : (Carrier) -> Carrier`.
//! Equations: left identity, right identity, associativity, left inverse, right inverse.

use panproto_gat::{Equation, Operation, Sort, SortExpr, Term, Theory};

/// Sort name for the group carrier.
pub const CARRIER: &str = "Carrier";

/// Operation name for the group identity.
pub const ID_OP: &str = "identity";

/// Operation name for the group binary operation.
pub const OP_OP: &str = "op";

/// Operation name for the group inverse.
pub const INV_OP: &str = "inverse";

/// Build the canonical group theory.
///
/// The returned theory has one sort (`Carrier`), three operations
/// (`identity : Carrier`, `op : (Carrier, Carrier) -> Carrier`,
/// `inverse : (Carrier) -> Carrier`), and five equations encoding the
/// standard group axioms:
///
/// - `left_identity`: `op(identity(), x) = x`
/// - `right_identity`: `op(x, identity()) = x`
/// - `associativity`: `op(op(x, y), z) = op(x, op(y, z))`
/// - `left_inverse`: `op(inverse(x), x) = identity()`
/// - `right_inverse`: `op(x, inverse(x)) = identity()`
#[must_use]
pub fn theory() -> Theory {
    let carrier = SortExpr::app(CARRIER, Vec::new());

    let sorts = vec![Sort::simple(CARRIER)];

    let ops = vec![
        Operation::nullary(ID_OP, carrier.clone()),
        Operation::new(
            OP_OP,
            vec![("a".into(), carrier.clone()), ("b".into(), carrier.clone())],
            carrier.clone(),
        ),
        Operation::unary(INV_OP, "a", carrier.clone(), carrier),
    ];

    let id = || Term::app(ID_OP, vec![]);
    let op = |a: Term, b: Term| Term::app(OP_OP, vec![a, b]);
    let inv = |a: Term| Term::app(INV_OP, vec![a]);
    let x = || Term::var("x");
    let y = || Term::var("y");
    let z = || Term::var("z");

    let eqs = vec![
        Equation::new("left_identity", op(id(), x()), x()),
        Equation::new("right_identity", op(x(), id()), x()),
        Equation::new(
            "associativity",
            op(op(x(), y()), z()),
            op(x(), op(y(), z())),
        ),
        Equation::new("left_inverse", op(inv(x()), x()), id()),
        Equation::new("right_inverse", op(x(), inv(x())), id()),
    ];

    Theory::new("Group", sorts, ops, eqs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_theory_has_expected_shape() {
        let th = theory();
        assert_eq!(&*th.name, "Group");
        assert_eq!(th.sorts.len(), 1);
        assert!(th.has_sort(CARRIER));
        assert!(th.has_op(ID_OP));
        assert!(th.has_op(OP_OP));
        assert!(th.has_op(INV_OP));
        let eq_names: Vec<&str> = th.eqs.iter().map(|e| e.name.as_ref()).collect();
        for name in [
            "left_identity",
            "right_identity",
            "associativity",
            "left_inverse",
            "right_inverse",
        ] {
            assert!(eq_names.contains(&name), "missing equation: {name}");
        }
    }
}
