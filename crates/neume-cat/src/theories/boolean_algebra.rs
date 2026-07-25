//! Equational theory of Boolean algebras.
//!
//! The theory is independent of any presentation of sets. The bundled
//! [`crate::instances::sieve::SieveNormal`] model interprets it as purely
//! periodic subsets of the integers and is exhaustively certified on the
//! complete 64-element algebra of subsets of `Z/6Z`.

use panproto_gat::{Equation, Operation, Sort, SortExpr, Term, Theory};

/// Sort containing Boolean-algebra elements.
pub const CARRIER: &str = "Boolean";
/// Empty or bottom element operation.
pub const EMPTY_OP: &str = "empty";
/// Full or top element operation.
pub const FULL_OP: &str = "full";
/// Join or set-union operation.
pub const UNION_OP: &str = "union";
/// Meet or set-intersection operation.
pub const INTER_OP: &str = "inter";
/// Boolean-complement operation.
pub const COMPL_OP: &str = "compl";

/// Build the canonical Boolean-algebra theory.
#[must_use]
pub fn theory() -> Theory {
    let carrier = SortExpr::app(CARRIER, Vec::new());
    let binary = |name| {
        Operation::new(
            name,
            vec![
                ("left".into(), carrier.clone()),
                ("right".into(), carrier.clone()),
            ],
            carrier.clone(),
        )
    };
    let ops = vec![
        Operation::new(EMPTY_OP, vec![], carrier.clone()),
        Operation::new(FULL_OP, vec![], carrier.clone()),
        binary(UNION_OP),
        binary(INTER_OP),
        Operation::new(COMPL_OP, vec![("value".into(), carrier.clone())], carrier),
    ];

    let union = |left: Term, right: Term| Term::app(UNION_OP, vec![left, right]);
    let inter = |left: Term, right: Term| Term::app(INTER_OP, vec![left, right]);
    let compl = |value: Term| Term::app(COMPL_OP, vec![value]);
    let empty = || Term::app(EMPTY_OP, vec![]);
    let full = || Term::app(FULL_OP, vec![]);
    let a = || Term::var("a");
    let b = || Term::var("b");
    let c = || Term::var("c");

    let eqs = vec![
        Equation::new("union_commutativity", union(a(), b()), union(b(), a())),
        Equation::new("inter_commutativity", inter(a(), b()), inter(b(), a())),
        Equation::new(
            "union_associativity",
            union(union(a(), b()), c()),
            union(a(), union(b(), c())),
        ),
        Equation::new(
            "inter_associativity",
            inter(inter(a(), b()), c()),
            inter(a(), inter(b(), c())),
        ),
        Equation::new(
            "union_distributivity",
            union(a(), inter(b(), c())),
            inter(union(a(), b()), union(a(), c())),
        ),
        Equation::new(
            "inter_distributivity",
            inter(a(), union(b(), c())),
            union(inter(a(), b()), inter(a(), c())),
        ),
        Equation::new("union_absorption", union(a(), inter(a(), b())), a()),
        Equation::new("inter_absorption", inter(a(), union(a(), b())), a()),
        Equation::new("union_complementation", union(a(), compl(a())), full()),
        Equation::new("inter_complementation", inter(a(), compl(a())), empty()),
        Equation::new(
            "de_morgan_union",
            compl(union(a(), b())),
            inter(compl(a()), compl(b())),
        ),
        Equation::new(
            "de_morgan_inter",
            compl(inter(a(), b())),
            union(compl(a()), compl(b())),
        ),
        Equation::new("union_identity", union(a(), empty()), a()),
        Equation::new("inter_identity", inter(a(), full()), a()),
        Equation::new("union_bound", union(a(), full()), full()),
        Equation::new("inter_bound", inter(a(), empty()), empty()),
    ];

    Theory::new("BooleanAlgebra", vec![Sort::simple(CARRIER)], ops, eqs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theory_has_complete_boolean_algebra_surface() {
        let theory = theory();
        assert_eq!(&*theory.name, "BooleanAlgebra");
        for operation in [EMPTY_OP, FULL_OP, UNION_OP, INTER_OP, COMPL_OP] {
            assert!(theory.has_op(operation), "missing operation {operation}");
        }
        let equations = theory
            .eqs
            .iter()
            .map(|equation| equation.name.as_ref())
            .collect::<Vec<_>>();
        for equation in [
            "union_commutativity",
            "inter_commutativity",
            "union_associativity",
            "inter_associativity",
            "union_distributivity",
            "inter_distributivity",
            "union_absorption",
            "inter_absorption",
            "union_complementation",
            "inter_complementation",
            "de_morgan_union",
            "de_morgan_inter",
        ] {
            assert!(equations.contains(&equation), "missing equation {equation}");
        }
    }
}
