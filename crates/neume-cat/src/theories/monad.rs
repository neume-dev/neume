//! The theory of a monad on a fixed base set `A`, as a [`panproto_gat::Theory`].
//!
//! # Theoretical setup
//!
//! A *monad* `(T, η, μ)` on Set consists of:
//!
//! - an endofunctor `T : Set → Set`,
//! - a natural transformation `η : Id ⇒ T` (unit, often written `return` or
//!   `pure`),
//! - a natural transformation `μ : T ∘ T ⇒ T` (multiplication, often written
//!   `join`),
//!
//! satisfying the three monad laws (left unit, right unit, associativity):
//!
//! - `μ ∘ (η T) = id_T`            (right unit)
//! - `μ ∘ (T η) = id_T`            (left unit)
//! - `μ ∘ (μ T) = μ ∘ (T μ)`       (associativity)
//!
//! Equivalently, in the Kleisli (`>>=` / `bind`) presentation:
//!
//! - `pure(x) >>= f = f(x)`                       (left identity)
//! - `m >>= pure = m`                              (right identity)
//! - `(m >>= f) >>= g = m >>= (λx. f(x) >>= g)`   (associativity)
//!
//! The Kleisli formulation is more convenient for first-order encoding: we
//! avoid quantifying over function values by encoding "Kleisli arrows" as a
//! separate sort `KArr` and treating `bind` as an operation
//! `bind : (TA, KArr) -> TA`.
//!
//! # Encoding (Kleisli)
//!
//! Sorts:
//!   - `A`: the (finite) base set.
//!   - `TA`: the monad-applied set `T(A)`.
//!   - `KArr`: the set of sampled Kleisli arrows `A → T(A)`.
//!
//! Operations:
//!   - `pure : A -> TA` (the unit `η`).
//!   - `apply_k : (KArr, A) -> TA` (application of a Kleisli arrow to a
//!     base value).
//!   - `bind : (TA, KArr) -> TA` (Kleisli `>>=`).
//!   - `pure_k : KArr` (the Kleisli identity `λx. pure(x)`).
//!   - `compose_k : (KArr, KArr) -> KArr` (Kleisli composition; first arg
//!     applied second).
//!
//! Equations:
//!   - `pure_k_def`: `apply_k(pure_k(), x) = pure(x)` (the Kleisli identity).
//!   - `compose_k_def`: `apply_k(compose_k(g, f), x) = bind(apply_k(f, x), g)`
//!     (Kleisli composition is `f` then `g` via bind).
//!   - `left_identity`: `bind(pure(x), f) = apply_k(f, x)`.
//!   - `right_identity`: `bind(m, pure_k()) = m`.
//!   - `associativity`: `bind(bind(m, f), g) = bind(m, compose_k(g, f))`.
//!
//! The three monad laws are stated at the bind level; the two `_def` equations
//! tie the Kleisli machinery to the underlying `pure` and `bind` operations.

use panproto_gat::{Equation, Operation, Sort, SortExpr, Term, Theory};

/// Sort name for the base set.
pub const A_SORT: &str = "A";
/// Sort name for the monad-applied set.
pub const TA_SORT: &str = "TA";
/// Sort name for Kleisli arrows.
pub const KARR_SORT: &str = "KArr";

/// Monad unit `pure`.
pub const PURE_OP: &str = "pure";
/// Apply a Kleisli arrow to a base value.
pub const APPLY_K_OP: &str = "apply_k";
/// Monadic bind.
pub const BIND_OP: &str = "bind";
/// Kleisli identity arrow.
pub const PURE_K_OP: &str = "pure_k";
/// Kleisli composition.
pub const COMPOSE_K_OP: &str = "compose_k";

/// Build the canonical monad theory.
#[must_use]
pub fn theory() -> Theory {
    let base_sort = SortExpr::app(A_SORT, Vec::new());
    let wrapped_sort = SortExpr::app(TA_SORT, Vec::new());
    let kleisli_sort = SortExpr::app(KARR_SORT, Vec::new());

    let sorts = vec![
        Sort::simple(A_SORT),
        Sort::simple(TA_SORT),
        Sort::simple(KARR_SORT),
    ];

    let ops = vec![
        Operation::unary(PURE_OP, "x", base_sort.clone(), wrapped_sort.clone()),
        Operation::new(
            APPLY_K_OP,
            vec![
                ("f".into(), kleisli_sort.clone()),
                ("x".into(), base_sort.clone()),
            ],
            wrapped_sort.clone(),
        ),
        Operation::new(
            BIND_OP,
            vec![
                ("m".into(), wrapped_sort.clone()),
                ("f".into(), kleisli_sort.clone()),
            ],
            wrapped_sort,
        ),
        Operation::nullary(PURE_K_OP, kleisli_sort.clone()),
        Operation::new(
            COMPOSE_K_OP,
            vec![
                ("g".into(), kleisli_sort.clone()),
                ("f".into(), kleisli_sort.clone()),
            ],
            kleisli_sort,
        ),
    ];

    let pure = |x: Term| Term::app(PURE_OP, vec![x]);
    let apply_k = |f: Term, x: Term| Term::app(APPLY_K_OP, vec![f, x]);
    let bind = |m: Term, f: Term| Term::app(BIND_OP, vec![m, f]);
    let pure_k = || Term::app(PURE_K_OP, vec![]);
    let compose_k = |g: Term, f: Term| Term::app(COMPOSE_K_OP, vec![g, f]);

    let value_term = || Term::var("x");
    let first_arrow = || Term::var("f");
    let second_arrow = || Term::var("g");
    let wrapped_value = || Term::var("m");

    let eqs = vec![
        Equation::new(
            "pure_k_def",
            apply_k(pure_k(), value_term()),
            pure(value_term()),
        ),
        Equation::new(
            "compose_k_def",
            apply_k(compose_k(second_arrow(), first_arrow()), value_term()),
            bind(apply_k(first_arrow(), value_term()), second_arrow()),
        ),
        Equation::new(
            "left_identity",
            bind(pure(value_term()), first_arrow()),
            apply_k(first_arrow(), value_term()),
        ),
        Equation::new(
            "right_identity",
            bind(wrapped_value(), pure_k()),
            wrapped_value(),
        ),
        Equation::new(
            "associativity",
            bind(bind(wrapped_value(), first_arrow()), second_arrow()),
            bind(wrapped_value(), compose_k(second_arrow(), first_arrow())),
        ),
    ];

    Theory::new("Monad", sorts, ops, eqs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monad_theory_shape() {
        let th = theory();
        assert_eq!(&*th.name, "Monad");
        for s in [A_SORT, TA_SORT, KARR_SORT] {
            assert!(th.has_sort(s));
        }
        for op in [PURE_OP, APPLY_K_OP, BIND_OP, PURE_K_OP, COMPOSE_K_OP] {
            assert!(th.has_op(op));
        }
        let eq_names: Vec<&str> = th.eqs.iter().map(|e| e.name.as_ref()).collect();
        for n in [
            "left_identity",
            "right_identity",
            "associativity",
            "pure_k_def",
            "compose_k_def",
        ] {
            assert!(eq_names.contains(&n), "missing {n}");
        }
    }
}
