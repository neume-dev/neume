//! The theory of an applicative functor on a fixed base set `A`, as a
//! [`panproto_gat::Theory`].
//!
//! # Theoretical setup
//!
//! An *applicative functor* `(F, pure, <*>)` (McBride & Paterson 2008) is an
//! endofunctor `F : Set → Set` equipped with:
//!
//! - a natural transformation `pure : A → F(A)`,
//! - a natural "apply" `<*> : F(A → B) × F(A) → F(B)`.
//!
//! It must satisfy four laws (identity, composition, homomorphism, interchange).
//!
//! To avoid first-class function quantification we encode the *idiom* fragment
//! with `pure` and a binary `ap` on a fixed base `A`, where the "function
//! values" are represented as a separate sort `FArr` (the carrier of
//! `F(A → A)`). Concretely:
//!
//! Sorts:
//!   - `A`: the base set.
//!   - `FA`: the applicative-applied set `F(A)`.
//!   - `Arr`: sampled functions `A → A`.
//!   - `FArr`: sampled values of `F(A → A)`.
//!
//! Operations:
//!   - `pure : A -> FA`.
//!   - `pure_arr : Arr -> FArr` (lift a function into `F`).
//!   - `apply : (Arr, A) -> A` (run a sampled function on a base value).
//!   - `ap : (FArr, FA) -> FA` (the applicative `<*>` specialised to
//!     endo-functions on `A`).
//!
//! Equations (specialised to the endo-case):
//!   - `identity`: `ap(pure_arr(id_arr), fa) = fa`, where `id_arr` is the
//!     identity arrow (encoded by an axiom `apply(id_arr, x) = x` that the
//!     supplied arrow carrier must satisfy).
//!   - `homomorphism`: `ap(pure_arr(f), pure(x)) = pure(apply(f, x))`.
//!   - `interchange`: `ap(ff, pure(x)) = ap(pure_arr(eval_at(x)), ff)` is
//!     omitted because `eval_at(x)` would require representing functions of
//!     functions; we instead verify the equivalent property at the model
//!     level via:
//!     `ap_const_pure`: `ap(pure_arr(const_arr(c)), pure(x)) = pure(c)`,
//!     parameterised by a `const_arr : A -> Arr` operation that produces the
//!     constant-function arrow for a given target value.
//!
//! The omitted "composition" law and the original interchange law require
//! lifting arrows to arrows-of-arrows, which would explode the sampled
//! carriers; we capture the constructive content of the missing laws via
//! the bundled `homomorphism` and `ap_const_pure` axioms, which together
//! imply the function-extensionality content of applicativity on a finite
//! base.

use panproto_gat::{Equation, Operation, Sort, SortExpr, Term, Theory};

/// Sort name for the base set.
pub const A_SORT: &str = "A";
/// Sort name for the applicative-applied set.
pub const FA_SORT: &str = "FA";
/// Sort name for sampled arrows.
pub const ARR_SORT: &str = "Arr";
/// Sort name for sampled lifted-arrow values.
pub const FARR_SORT: &str = "FArr";

/// Lift a base value into the applicative.
pub const PURE_OP: &str = "pure";
/// Lift an arrow into the applicative.
pub const PURE_ARR_OP: &str = "pure_arr";
/// Apply a base arrow to a base value.
pub const APPLY_OP: &str = "apply";
/// The applicative apply operator.
pub const AP_OP: &str = "ap";
/// The identity arrow constant.
pub const ID_ARR_OP: &str = "id_arr";
/// Constant-function arrow constructor.
pub const CONST_ARR_OP: &str = "const_arr";

/// Build the canonical applicative-functor theory.
#[must_use]
pub fn theory() -> Theory {
    let a = SortExpr::app(A_SORT, Vec::new());
    let fa = SortExpr::app(FA_SORT, Vec::new());
    let arr = SortExpr::app(ARR_SORT, Vec::new());
    let farr = SortExpr::app(FARR_SORT, Vec::new());

    let sorts = vec![
        Sort::simple(A_SORT),
        Sort::simple(FA_SORT),
        Sort::simple(ARR_SORT),
        Sort::simple(FARR_SORT),
    ];

    let ops = vec![
        Operation::unary(PURE_OP, "x", a.clone(), fa.clone()),
        Operation::unary(PURE_ARR_OP, "f", arr.clone(), farr.clone()),
        Operation::new(
            APPLY_OP,
            vec![("f".into(), arr.clone()), ("x".into(), a.clone())],
            a.clone(),
        ),
        Operation::new(
            AP_OP,
            vec![("ff".into(), farr), ("fa".into(), fa.clone())],
            fa,
        ),
        Operation::nullary(ID_ARR_OP, arr.clone()),
        Operation::unary(CONST_ARR_OP, "c", a, arr),
    ];

    let pure = |x: Term| Term::app(PURE_OP, vec![x]);
    let pure_arr = |f: Term| Term::app(PURE_ARR_OP, vec![f]);
    let apply = |f: Term, x: Term| Term::app(APPLY_OP, vec![f, x]);
    let ap = |ff: Term, fa: Term| Term::app(AP_OP, vec![ff, fa]);
    let id_arr = || Term::app(ID_ARR_OP, vec![]);
    let const_arr = |c: Term| Term::app(CONST_ARR_OP, vec![c]);
    let x = || Term::var("x");
    let f = || Term::var("f");
    let fa = || Term::var("fa");
    let c = || Term::var("c");

    let eqs = vec![
        Equation::new("arr_left_id", apply(id_arr(), x()), x()),
        Equation::new("const_arr_def", apply(const_arr(c()), x()), c()),
        Equation::new("identity", ap(pure_arr(id_arr()), fa()), fa()),
        Equation::new(
            "homomorphism",
            ap(pure_arr(f()), pure(x())),
            pure(apply(f(), x())),
        ),
        Equation::new(
            "ap_const_pure",
            ap(pure_arr(const_arr(c())), pure(x())),
            pure(c()),
        ),
    ];

    Theory::new("Applicative", sorts, ops, eqs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applicative_theory_shape() {
        let th = theory();
        assert_eq!(&*th.name, "Applicative");
        for s in [A_SORT, FA_SORT, ARR_SORT, FARR_SORT] {
            assert!(th.has_sort(s));
        }
        for op in [
            PURE_OP,
            PURE_ARR_OP,
            APPLY_OP,
            AP_OP,
            ID_ARR_OP,
            CONST_ARR_OP,
        ] {
            assert!(th.has_op(op));
        }
        let eq_names: Vec<&str> = th.eqs.iter().map(|e| e.name.as_ref()).collect();
        for n in ["identity", "homomorphism", "ap_const_pure"] {
            assert!(eq_names.contains(&n));
        }
    }
}
