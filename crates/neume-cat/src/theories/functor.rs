//! The theory of an endofunctor on a fixed base set `A`, as a
//! [`panproto_gat::Theory`].
//!
//! # Theoretical setup
//!
//! An *endofunctor* `F : Set → Set` assigns to each set `X` a set `F(X)` and
//! to each function `f : X → Y` a function `F(f) : F(X) → F(Y)` satisfying:
//!
//! - `F(id_X) = id_{F(X)}` (preservation of identity)
//! - `F(g ∘ f) = F(g) ∘ F(f)` (preservation of composition)
//!
//! For the Rust trait surface we use the standard GAT-based encoding
//! (see [`crate::traits::Functor`]); for the panproto-gat presentation we fix
//! the base set `A` (taking `X = Y = A` and arrows in the *endo-monoid*
//! `A → A`) and quantify the laws over all sampled endomorphisms of `A`.
//! This produces a fully checkable theory whose model carrier is finite when
//! `A` is finite.
//!
//! # Encoding
//!
//! Sorts:
//!   - `A`: the (finite) base set.
//!   - `FA`: the functor-applied set `F(A)`.
//!   - `Arr`: the set of sampled endomorphisms `A → A`.
//!
//! Operations:
//!   - `apply : (Arr, A) -> A` — application of an arrow to a base value.
//!   - `id_arr : Arr` — the identity endomorphism.
//!   - `compose_arr : (Arr, Arr) -> Arr` — function composition (first arg
//!     is the outer / applied-second).
//!   - `map : (Arr, FA) -> FA` — the functor's action on arrows.
//!
//! Equations:
//!   - `arr_left_id`: `apply(id_arr(), x) = x`
//!   - `arr_assoc`: `apply(compose_arr(g, f), x) = apply(g, apply(f, x))`
//!   - `map_id`: `map(id_arr(), fa) = fa`
//!   - `map_compose`: `map(compose_arr(g, f), fa) = map(g, map(f, fa))`
//!
//! The first two axioms certify that `Arr` is an honest monoid of
//! endomorphisms acting on `A`; the last two are the functoriality laws on
//! the chosen arrows.

use panproto_gat::{Equation, Operation, Sort, SortExpr, Term, Theory};

/// Sort name for the base set.
pub const A_SORT: &str = "A";
/// Sort name for the functor-applied set.
pub const FA_SORT: &str = "FA";
/// Sort name for the arrow set.
pub const ARR_SORT: &str = "Arr";

/// Apply an arrow to a base value.
pub const APPLY_OP: &str = "apply";
/// Identity arrow constant.
pub const ID_ARR_OP: &str = "id_arr";
/// Arrow composition.
pub const COMPOSE_ARR_OP: &str = "compose_arr";
/// Functor map.
pub const MAP_OP: &str = "map";

/// Build the canonical endofunctor theory.
#[must_use]
pub fn theory() -> Theory {
    let a = SortExpr::app(A_SORT, Vec::new());
    let fa = SortExpr::app(FA_SORT, Vec::new());
    let arr = SortExpr::app(ARR_SORT, Vec::new());

    let sorts = vec![
        Sort::simple(A_SORT),
        Sort::simple(FA_SORT),
        Sort::simple(ARR_SORT),
    ];

    let ops = vec![
        Operation::new(
            APPLY_OP,
            vec![("f".into(), arr.clone()), ("x".into(), a.clone())],
            a,
        ),
        Operation::nullary(ID_ARR_OP, arr.clone()),
        Operation::new(
            COMPOSE_ARR_OP,
            vec![("g".into(), arr.clone()), ("f".into(), arr.clone())],
            arr.clone(),
        ),
        Operation::new(
            MAP_OP,
            vec![("f".into(), arr), ("fa".into(), fa.clone())],
            fa,
        ),
    ];

    let apply = |f: Term, x: Term| Term::app(APPLY_OP, vec![f, x]);
    let map = |f: Term, fa: Term| Term::app(MAP_OP, vec![f, fa]);
    let id_arr = || Term::app(ID_ARR_OP, vec![]);
    let compose_arr = |g: Term, f: Term| Term::app(COMPOSE_ARR_OP, vec![g, f]);

    let x = || Term::var("x");
    let f = || Term::var("f");
    let g = || Term::var("g");
    let fa = || Term::var("fa");

    let eqs = vec![
        Equation::new("arr_left_id", apply(id_arr(), x()), x()),
        Equation::new(
            "arr_assoc",
            apply(compose_arr(g(), f()), x()),
            apply(g(), apply(f(), x())),
        ),
        Equation::new("map_id", map(id_arr(), fa()), fa()),
        Equation::new(
            "map_compose",
            map(compose_arr(g(), f()), fa()),
            map(g(), map(f(), fa())),
        ),
    ];

    Theory::new("Endofunctor", sorts, ops, eqs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn functor_theory_shape() {
        let th = theory();
        assert_eq!(&*th.name, "Endofunctor");
        for s in [A_SORT, FA_SORT, ARR_SORT] {
            assert!(th.has_sort(s));
        }
        for op in [APPLY_OP, ID_ARR_OP, COMPOSE_ARR_OP, MAP_OP] {
            assert!(th.has_op(op));
        }
        let eq_names: Vec<&str> = th.eqs.iter().map(|e| e.name.as_ref()).collect();
        for name in ["arr_left_id", "arr_assoc", "map_id", "map_compose"] {
            assert!(eq_names.contains(&name));
        }
    }
}
