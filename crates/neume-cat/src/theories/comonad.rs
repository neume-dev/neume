//! The theory of a comonad on a fixed base set `A`, as a [`panproto_gat::Theory`].
//!
//! # Theoretical setup
//!
//! A *comonad* `(W, ε, δ)` on Set is the categorical dual of a monad:
//!
//! - an endofunctor `W : Set → Set`,
//! - a natural transformation `ε : W ⇒ Id` (counit / `extract`),
//! - a natural transformation `δ : W ⇒ W ∘ W` (comultiplication / `duplicate`),
//!
//! satisfying the three comonad laws (left unit, right unit, coassociativity):
//!
//! - `(ε W) ∘ δ = id_W`            (right unit)
//! - `(W ε) ∘ δ = id_W`            (left unit)
//! - `(W δ) ∘ δ = (δ W) ∘ δ`        (coassociativity)
//!
//! Equivalently, in the co-Kleisli (`extend`) presentation:
//!
//! - `extract ∘ extend(f) = f`                     (left identity)
//! - `extend(extract) = id`                         (right identity)
//! - `extend(f) ∘ extend(g) = extend(f ∘ extend(g))` (associativity)
//!
//! As with the [`super::monad`] theory we encode co-Kleisli arrows
//! (`W(A) → A`) as a separate sort `CoKArr` so that the laws can be stated
//! without first-class function quantification.
//!
//! # Encoding (co-Kleisli)
//!
//! Sorts:
//!   - `A`: the base set.
//!   - `WA`: the comonad-applied set `W(A)`.
//!   - `CoKArr`: the set of sampled co-Kleisli arrows `W(A) → A`.
//!
//! Operations:
//!   - `extract : WA -> A` (the counit `ε`).
//!   - `apply_ck : (CoKArr, WA) -> A` (application of a co-Kleisli arrow to
//!     a wrapped value).
//!   - `extend : (CoKArr, WA) -> WA` (co-Kleisli extend; first arg is the
//!     co-Kleisli arrow, second is the value to extend over).
//!   - `extract_k : CoKArr` (the co-Kleisli identity `λwa. extract(wa)`).
//!   - `compose_ck : (CoKArr, CoKArr) -> CoKArr` (co-Kleisli composition;
//!     `(g ∘ck f)(wa) = g(extend(f, wa))`).
//!
//! Equations:
//!   - `extract_k_def`: `apply_ck(extract_k(), wa) = extract(wa)`.
//!   - `compose_ck_def`:
//!     `apply_ck(compose_ck(g, f), wa) = apply_ck(g, extend(f, wa))`.
//!   - `left_identity`: `apply_ck(f, extend(f, wa)) = apply_ck(f, wa)`:  //!     comonadic left unit reformulated co-Kleisli: extracting from an
//!     comonadic left unit reformulated co-Kleisli: extracting from an
//!     extension by `f` recovers what `f` would have produced directly.
//!     (Standard form: `extract(extend(f, wa)) = apply_ck(f, wa)`. We use the
//!     symmetric form so that both sides type as `A`, which is enumerable.)
//!   - `right_identity`: `extend(extract_k(), wa) = wa`.
//!   - `associativity`:
//!     `extend(g, extend(f, wa)) = extend(compose_ck(g, f), wa)`.

use panproto_gat::{Equation, Operation, Sort, SortExpr, Term, Theory};

/// Sort name for the base set.
pub const A_SORT: &str = "A";
/// Sort name for the comonad-applied set.
pub const WA_SORT: &str = "WA";
/// Sort name for co-Kleisli arrows.
pub const COKARR_SORT: &str = "CoKArr";

/// Comonad counit `extract`.
pub const EXTRACT_OP: &str = "extract";
/// Apply a co-Kleisli arrow to a wrapped value.
pub const APPLY_CK_OP: &str = "apply_ck";
/// Co-Kleisli `extend`.
pub const EXTEND_OP: &str = "extend";
/// Co-Kleisli identity arrow.
pub const EXTRACT_K_OP: &str = "extract_k";
/// Co-Kleisli composition.
pub const COMPOSE_CK_OP: &str = "compose_ck";

/// Build the canonical comonad theory.
#[must_use]
pub fn theory() -> Theory {
    let a = SortExpr::app(A_SORT, Vec::new());
    let wa = SortExpr::app(WA_SORT, Vec::new());
    let ck = SortExpr::app(COKARR_SORT, Vec::new());

    let sorts = vec![
        Sort::simple(A_SORT),
        Sort::simple(WA_SORT),
        Sort::simple(COKARR_SORT),
    ];

    let ops = vec![
        Operation::unary(EXTRACT_OP, "wa", wa.clone(), a.clone()),
        Operation::new(
            APPLY_CK_OP,
            vec![("f".into(), ck.clone()), ("wa".into(), wa.clone())],
            a,
        ),
        Operation::new(
            EXTEND_OP,
            vec![("f".into(), ck.clone()), ("wa".into(), wa.clone())],
            wa,
        ),
        Operation::nullary(EXTRACT_K_OP, ck.clone()),
        Operation::new(
            COMPOSE_CK_OP,
            vec![("g".into(), ck.clone()), ("f".into(), ck.clone())],
            ck,
        ),
    ];

    let extract = |w: Term| Term::app(EXTRACT_OP, vec![w]);
    let apply_ck = |f: Term, w: Term| Term::app(APPLY_CK_OP, vec![f, w]);
    let extend = |f: Term, w: Term| Term::app(EXTEND_OP, vec![f, w]);
    let extract_k = || Term::app(EXTRACT_K_OP, vec![]);
    let compose_ck = |g: Term, f: Term| Term::app(COMPOSE_CK_OP, vec![g, f]);

    let wa = || Term::var("wa");
    let f = || Term::var("f");
    let g = || Term::var("g");

    let eqs = vec![
        Equation::new("extract_k_def", apply_ck(extract_k(), wa()), extract(wa())),
        Equation::new(
            "compose_ck_def",
            apply_ck(compose_ck(g(), f()), wa()),
            apply_ck(g(), extend(f(), wa())),
        ),
        Equation::new(
            "left_identity",
            extract(extend(f(), wa())),
            apply_ck(f(), wa()),
        ),
        Equation::new("right_identity", extend(extract_k(), wa()), wa()),
        Equation::new(
            "associativity",
            extend(g(), extend(f(), wa())),
            extend(compose_ck(g(), f()), wa()),
        ),
    ];

    Theory::new("Comonad", sorts, ops, eqs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comonad_theory_shape() {
        let th = theory();
        assert_eq!(&*th.name, "Comonad");
        for s in [A_SORT, WA_SORT, COKARR_SORT] {
            assert!(th.has_sort(s));
        }
        for op in [
            EXTRACT_OP,
            APPLY_CK_OP,
            EXTEND_OP,
            EXTRACT_K_OP,
            COMPOSE_CK_OP,
        ] {
            assert!(th.has_op(op));
        }
        let eq_names: Vec<&str> = th.eqs.iter().map(|e| e.name.as_ref()).collect();
        for n in [
            "left_identity",
            "right_identity",
            "associativity",
            "extract_k_def",
            "compose_ck_def",
        ] {
            assert!(eq_names.contains(&n));
        }
    }
}
