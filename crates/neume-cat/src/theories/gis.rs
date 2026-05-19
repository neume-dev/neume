//! The theory of Generalized Interval Systems (Lewin 1987), extending
//! [`super::group_action`].
//!
//! A GIS is a simply transitive right group action. The operation
//! `interval : (X, X) -> Carrier` returns the unique group element carrying its
//! first argument to its second. The two GIS axioms beyond group action are:
//!
//! - `interval_action`: `act(a, interval(a, b)) = b`
//! - `interval_unique`: `interval(a, act(a, g)) = g`
//!
//! Together with the group laws and action compatibility, these encode simple
//! transitivity: the action map `X -> X, x ↦ act(x, g)` is a bijection for every
//! `g`, and there is exactly one `g` carrying any source to any target.

use panproto_gat::{Equation, Operation, SortExpr, Term, Theory};

use super::{group, group_action};

/// Operation name for the interval map.
pub const INTERVAL_OP: &str = "interval";

/// Build the canonical GIS theory.
#[must_use]
pub fn theory() -> Theory {
    let parent = group_action::theory();
    let carrier = SortExpr::app(group::CARRIER, Vec::new());
    let x_sort = SortExpr::app(group_action::X_SORT, Vec::new());

    let mut ops = parent.ops.clone();
    ops.push(Operation::new(
        INTERVAL_OP,
        vec![("a".into(), x_sort.clone()), ("b".into(), x_sort)],
        carrier,
    ));

    let act = |x: Term, g: Term| Term::app(group_action::ACT_OP, vec![x, g]);
    let interval = |a: Term, b: Term| Term::app(INTERVAL_OP, vec![a, b]);
    let a = || Term::var("a");
    let b = || Term::var("b");
    let g = || Term::var("g");

    let mut eqs = parent.eqs.clone();
    eqs.push(Equation::new(
        "interval_action",
        act(a(), interval(a(), b())),
        b(),
    ));
    eqs.push(Equation::new(
        "interval_unique",
        interval(a(), act(a(), g())),
        g(),
    ));

    Theory::new("Gis", parent.sorts.clone(), ops, eqs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gis_theory_extends_group_action() {
        let th = theory();
        assert_eq!(&*th.name, "Gis");
        assert!(th.has_op(INTERVAL_OP));
        let eq_names: Vec<&str> = th.eqs.iter().map(|e| e.name.as_ref()).collect();
        for required in [
            "left_identity",
            "right_identity",
            "associativity",
            "left_inverse",
            "right_inverse",
            "identity_action",
            "compatibility",
            "interval_action",
            "interval_unique",
        ] {
            assert!(eq_names.contains(&required), "missing equation: {required}");
        }
    }
}
