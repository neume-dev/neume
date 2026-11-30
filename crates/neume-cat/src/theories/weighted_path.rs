//! Equational theories for weighted path composition and choice.
//!
//! The base theory deliberately stops short of calling every model a
//! semiring. It states:
//!
//! - `sequential` with `one` is a monoid;
//! - `alternative` with `zero` is a commutative idempotent monoid; and
//! - `zero` is absorbing for `sequential`.
//!
//! [`semiring_theory`] adds distributivity. A concrete model may use that
//! stronger theory only when its policy order is invariant under adding the
//! same path suffix or prefix. See
//! [`crate::traits::DistributiveWeightedPathAlgebra`].

use panproto_gat::{Equation, Operation, Sort, SortExpr, Term, Theory};

/// Sort containing path weights, including the unreachable value.
pub const WEIGHT: &str = "Weight";

/// Hard infeasibility and the identity for alternative selection.
pub const ZERO_OP: &str = "zero";

/// Empty reachable path and the identity for sequential composition.
pub const ONE_OP: &str = "one";

/// Sequential path composition.
pub const SEQUENTIAL_OP: &str = "sequential";

/// Deterministic selection of the no-worse alternative.
pub const ALTERNATIVE_OP: &str = "alternative";

fn signature() -> Vec<Operation> {
    let weight = SortExpr::app(WEIGHT, Vec::new());
    let binary = |name| {
        Operation::new(
            name,
            vec![
                ("left".into(), weight.clone()),
                ("right".into(), weight.clone()),
            ],
            weight.clone(),
        )
    };
    vec![
        Operation::nullary(ZERO_OP, weight.clone()),
        Operation::nullary(ONE_OP, weight.clone()),
        binary(SEQUENTIAL_OP),
        binary(ALTERNATIVE_OP),
    ]
}

fn base_equations() -> Vec<Equation> {
    let zero = || Term::app(ZERO_OP, Vec::new());
    let one = || Term::app(ONE_OP, Vec::new());
    let sequential = |left: Term, right: Term| Term::app(SEQUENTIAL_OP, vec![left, right]);
    let alternative = |left: Term, right: Term| Term::app(ALTERNATIVE_OP, vec![left, right]);
    let a = || Term::var("a");
    let b = || Term::var("b");
    let c = || Term::var("c");

    vec![
        Equation::new("sequential_left_identity", sequential(one(), a()), a()),
        Equation::new("sequential_right_identity", sequential(a(), one()), a()),
        Equation::new(
            "sequential_associativity",
            sequential(sequential(a(), b()), c()),
            sequential(a(), sequential(b(), c())),
        ),
        Equation::new("alternative_left_identity", alternative(zero(), a()), a()),
        Equation::new("alternative_right_identity", alternative(a(), zero()), a()),
        Equation::new(
            "alternative_associativity",
            alternative(alternative(a(), b()), c()),
            alternative(a(), alternative(b(), c())),
        ),
        Equation::new(
            "alternative_commutativity",
            alternative(a(), b()),
            alternative(b(), a()),
        ),
        Equation::new("alternative_idempotence", alternative(a(), a()), a()),
        Equation::new("zero_left_annihilator", sequential(zero(), a()), zero()),
        Equation::new("zero_right_annihilator", sequential(a(), zero()), zero()),
    ]
}

/// Build the base weighted-path theory.
///
/// This theory is two monoids sharing an absorbing element. It does not assert
/// distributivity and therefore does not, by itself, assert a semiring.
#[must_use]
pub fn theory() -> Theory {
    Theory::new(
        "WeightedPathAlgebra",
        vec![Sort::simple(WEIGHT)],
        signature(),
        base_equations(),
    )
}

/// Build the stronger idempotent-semiring theory.
///
/// Models must additionally make sequential composition distribute over
/// alternative selection on both sides.
#[must_use]
pub fn semiring_theory() -> Theory {
    let sequential = |left: Term, right: Term| Term::app(SEQUENTIAL_OP, vec![left, right]);
    let alternative = |left: Term, right: Term| Term::app(ALTERNATIVE_OP, vec![left, right]);
    let a = || Term::var("a");
    let b = || Term::var("b");
    let c = || Term::var("c");
    let mut equations = base_equations();
    equations.extend([
        Equation::new(
            "left_distributivity",
            sequential(a(), alternative(b(), c())),
            alternative(sequential(a(), b()), sequential(a(), c())),
        ),
        Equation::new(
            "right_distributivity",
            sequential(alternative(a(), b()), c()),
            alternative(sequential(a(), c()), sequential(b(), c())),
        ),
    ]);
    Theory::new(
        "WeightedPathSemiring",
        vec![Sort::simple(WEIGHT)],
        signature(),
        equations,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_theory_does_not_overclaim_distributivity() {
        let theory = theory();
        assert_eq!(&*theory.name, "WeightedPathAlgebra");
        assert!(theory.has_sort(WEIGHT));
        for operation in [ZERO_OP, ONE_OP, SEQUENTIAL_OP, ALTERNATIVE_OP] {
            assert!(theory.has_op(operation), "missing {operation}");
        }
        assert!(
            !theory
                .eqs
                .iter()
                .any(|equation| equation.name.contains("distributivity"))
        );
    }

    #[test]
    fn stronger_theory_names_both_distributive_laws() {
        let theory = semiring_theory();
        let names = theory
            .eqs
            .iter()
            .map(|equation| equation.name.as_ref())
            .collect::<Vec<_>>();
        assert!(names.contains(&"left_distributivity"));
        assert!(names.contains(&"right_distributivity"));
    }
}
