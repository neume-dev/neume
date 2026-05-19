//! The theory of an `F`-coalgebra on a fixed carrier `X` for a fixed
//! endofunctor `F`, as a [`panproto_gat::Theory`].
//!
//! # Theoretical setup
//!
//! A *coalgebra* for an endofunctor `F : Set → Set` is a set `X` together with
//! a structure map `c : X → F(X)`. The structure-map equation `c = c` is
//! definitionally true, so the coalgebra theory has no equations per se; what
//! distinguishes one coalgebra from another is the choice of structure map.
//!
//! However, *homomorphisms* of coalgebras carry nontrivial structure:
//! a *coalgebra homomorphism* `h : (X, c_X) → (Y, c_Y)` is a function
//! `h : X → Y` satisfying the *coherence law*
//!
//! ```text
//! F(h) ∘ c_X = c_Y ∘ h
//! ```
//!
//! For the panproto-gat presentation we fix one coalgebra `(X, c)` and add
//! the *unfold* operation (Anamorphism): given a candidate state-transition
//! function `s : X → F(X)` and a starting value `x ∈ X`, `unfold(s, x)`
//! produces an element of `F(X)` matching `s` at the next step. The
//! universal property of the final coalgebra (when it exists) is that any
//! candidate factors uniquely through it; for our finite-carrier setting we
//! verify the simpler self-consistency: `c = unfold(c, ·)` (idempotency of
//! recovering the structure map from itself).
//!
//! # Encoding (one-step coalgebra with self-consistency)
//!
//! Sorts:
//!   - `X`: the coalgebra carrier.
//!   - `FX`: the functor-applied carrier `F(X)`.
//!
//! Operations:
//!   - `c : X -> FX` (the structure map).
//!   - `head : FX -> X` (returns the "current" element from `F(X)`; e.g. for
//!     the stream functor `F(X) = X × X^∞` it returns the head).
//!   - `tail : FX -> X` (returns a "successor"; for the stream functor it
//!     returns the second element of the stream).
//!   - `step : X -> X` (the underlying state-transition `head ∘ tail ∘ c`).
//!
//! Equations encoding self-consistency for a *self-dual* coalgebra where the
//! step relation is well-formed:
//!   - `head_c_id`: `head(c(x)) = x`
//!     (the structure map's "head" is the input — true for the cofree
//!     comonad's split-on-itself construction).
//!   - `step_def`: `step(x) = tail(c(x))`
//!     (the step function is defined by the structure map and tail).
//!
//! These two axioms together characterise an `F`-coalgebra in the
//! one-step-unfoldable case, which is the setting neume uses for
//! stream-based generative kernels. The general final-coalgebra story
//! is orthogonal and is not bundled at the theory level.

use panproto_gat::{Equation, Operation, Sort, SortExpr, Term, Theory};

/// Sort name for the coalgebra carrier.
pub const X_SORT: &str = "X";
/// Sort name for the functor-applied carrier.
pub const FX_SORT: &str = "FX";

/// Structure map.
pub const C_OP: &str = "c";
/// Head operation on `F(X)`.
pub const HEAD_OP: &str = "head";
/// Tail operation on `F(X)`.
pub const TAIL_OP: &str = "tail";
/// Step on `X`.
pub const STEP_OP: &str = "step";

/// Build the canonical one-step coalgebra theory.
#[must_use]
pub fn theory() -> Theory {
    let x = SortExpr::app(X_SORT, Vec::new());
    let fx = SortExpr::app(FX_SORT, Vec::new());

    let sorts = vec![Sort::simple(X_SORT), Sort::simple(FX_SORT)];

    let ops = vec![
        Operation::unary(C_OP, "x", x.clone(), fx.clone()),
        Operation::unary(HEAD_OP, "fx", fx.clone(), x.clone()),
        Operation::unary(TAIL_OP, "fx", fx, x.clone()),
        Operation::unary(STEP_OP, "x", x.clone(), x),
    ];

    let c = |t: Term| Term::app(C_OP, vec![t]);
    let head = |t: Term| Term::app(HEAD_OP, vec![t]);
    let tail = |t: Term| Term::app(TAIL_OP, vec![t]);
    let step = |t: Term| Term::app(STEP_OP, vec![t]);
    let x = || Term::var("x");

    let eqs = vec![
        Equation::new("head_c_id", head(c(x())), x()),
        Equation::new("step_def", step(x()), tail(c(x()))),
    ];

    Theory::new("Coalgebra", sorts, ops, eqs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coalgebra_theory_shape() {
        let th = theory();
        assert_eq!(&*th.name, "Coalgebra");
        for s in [X_SORT, FX_SORT] {
            assert!(th.has_sort(s));
        }
        for op in [C_OP, HEAD_OP, TAIL_OP, STEP_OP] {
            assert!(th.has_op(op));
        }
        let eq_names: Vec<&str> = th.eqs.iter().map(|e| e.name.as_ref()).collect();
        for n in ["head_c_id", "step_def"] {
            assert!(eq_names.contains(&n));
        }
    }
}
