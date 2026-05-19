//! The theory of right group actions, extending [`super::group`].
//!
//! Sorts: `Carrier` (the group), `X` (the action space).
//! Operations: `act : (X, Carrier) -> X` (the action).
//! Equations: identity action and compatibility with the group operation.

use panproto_gat::{Equation, Operation, Sort, SortExpr, Term, Theory};

use super::group;

/// Sort name for the action space.
pub const X_SORT: &str = "X";

/// Operation name for the action.
pub const ACT_OP: &str = "act";

/// Build the canonical group-action theory.
///
/// Extends [`super::group::theory`] with the action space `X`, the operation
/// `act : (X, Carrier) -> X`, and two equations:
///
/// - `identity_action`: `act(x, identity()) = x`
/// - `compatibility`: `act(x, op(g, h)) = act(act(x, g), h)`
#[must_use]
pub fn theory() -> Theory {
    let group_theory = group::theory();
    let carrier = SortExpr::app(group::CARRIER, Vec::new());
    let x_sort = SortExpr::app(X_SORT, Vec::new());

    let mut sorts = group_theory.sorts.clone();
    sorts.push(Sort::simple(X_SORT));

    let mut ops = group_theory.ops.clone();
    ops.push(Operation::new(
        ACT_OP,
        vec![("x".into(), x_sort.clone()), ("g".into(), carrier)],
        x_sort,
    ));

    let id = || Term::app(group::ID_OP, vec![]);
    let op = |a: Term, b: Term| Term::app(group::OP_OP, vec![a, b]);
    let act = |x: Term, g: Term| Term::app(ACT_OP, vec![x, g]);
    let x = || Term::var("x");
    let g = || Term::var("g");
    let h = || Term::var("h");

    let mut eqs = group_theory.eqs.clone();
    eqs.push(Equation::new("identity_action", act(x(), id()), x()));
    eqs.push(Equation::new(
        "compatibility",
        act(x(), op(g(), h())),
        act(act(x(), g()), h()),
    ));

    Theory::new("GroupAction", sorts, ops, eqs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_theory_has_expected_shape() {
        let th = theory();
        assert_eq!(&*th.name, "GroupAction");
        assert!(th.has_sort(group::CARRIER));
        assert!(th.has_sort(X_SORT));
        assert!(th.has_op(ACT_OP));
        assert!(th.has_op(group::OP_OP));
        let eq_names: Vec<&str> = th.eqs.iter().map(|e| e.name.as_ref()).collect();
        assert!(eq_names.contains(&"identity_action"));
        assert!(eq_names.contains(&"compatibility"));
        // Group axioms still present.
        assert!(eq_names.contains(&"associativity"));
    }
}
