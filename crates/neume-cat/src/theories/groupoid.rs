//! The theory of small groupoids as a [`panproto_gat::Theory`].
//!
//! A groupoid has a set of objects and, for each ordered pair `(a, b)`, a set
//! of morphisms `a -> b`. Every morphism has an inverse. Composition is partial:
//! `compose(f, g)` is defined only when the target of `f` equals the source of
//! `g`. We encode this via a typed source/target discipline:
//!
//! Sorts: `Obj` (objects), `Mor` (morphisms).
//! Operations:
//!   - `src : Mor -> Obj` (source object)
//!   - `tgt : Mor -> Obj` (target object)
//!   - `id : Obj -> Mor` (identity morphism at an object)
//!   - `compose : (Mor, Mor) -> Mor` (composition; partial — see equations)
//!   - `inverse : Mor -> Mor` (inverse morphism)
//!
//! Equations encoding the groupoid axioms:
//!   - `id_src`: `src(id(a)) = a`
//!   - `id_tgt`: `tgt(id(a)) = a`
//!   - `left_id`: `compose(id(src(f)), f) = f`
//!   - `right_id`: `compose(f, id(tgt(f))) = f`
//!   - `assoc`: `compose(compose(f, g), h) = compose(f, compose(g, h))`
//!   - `inv_src`: `src(inverse(f)) = tgt(f)`
//!   - `inv_tgt`: `tgt(inverse(f)) = src(f)`
//!   - `left_inv`: `compose(inverse(f), f) = id(tgt(f))`
//!   - `right_inv`: `compose(f, inverse(f)) = id(src(f))`
//!
//! Partiality of `compose` is enforced at the model level: a candidate model
//! must arrange its `compose` interpretation to return a sentinel value
//! whenever the typing condition `tgt(f) == src(g)` fails. The equations above
//! are universally quantified over typed pairs, so a complete model checks
//! them on every well-typed pair drawn from its finite carriers.

use panproto_gat::{Equation, Operation, Sort, SortExpr, Term, Theory};

/// Sort name for the object set.
pub const OBJ: &str = "Obj";

/// Sort name for the morphism set.
pub const MOR: &str = "Mor";

/// Operation name for the source map.
pub const SRC_OP: &str = "src";

/// Operation name for the target map.
pub const TGT_OP: &str = "tgt";

/// Operation name for the identity morphism constructor.
pub const ID_OP: &str = "id";

/// Operation name for composition.
pub const COMPOSE_OP: &str = "compose";

/// Operation name for inverse.
pub const INVERSE_OP: &str = "inverse";

/// Build the canonical groupoid theory.
#[must_use]
pub fn theory() -> Theory {
    let obj = SortExpr::app(OBJ, Vec::new());
    let mor = SortExpr::app(MOR, Vec::new());

    let sorts = vec![Sort::simple(OBJ), Sort::simple(MOR)];

    let ops = vec![
        Operation::unary(SRC_OP, "f", mor.clone(), obj.clone()),
        Operation::unary(TGT_OP, "f", mor.clone(), obj.clone()),
        Operation::unary(ID_OP, "a", obj, mor.clone()),
        Operation::new(
            COMPOSE_OP,
            vec![("f".into(), mor.clone()), ("g".into(), mor.clone())],
            mor.clone(),
        ),
        Operation::unary(INVERSE_OP, "f", mor.clone(), mor),
    ];

    let f = || Term::var("f");
    let g = || Term::var("g");
    let h = || Term::var("h");
    let a = || Term::var("a");
    let src = |x: Term| Term::app(SRC_OP, vec![x]);
    let tgt = |x: Term| Term::app(TGT_OP, vec![x]);
    let id = |x: Term| Term::app(ID_OP, vec![x]);
    let compose = |x: Term, y: Term| Term::app(COMPOSE_OP, vec![x, y]);
    let inverse = |x: Term| Term::app(INVERSE_OP, vec![x]);

    let eqs = vec![
        Equation::new("id_src", src(id(a())), a()),
        Equation::new("id_tgt", tgt(id(a())), a()),
        Equation::new("left_id", compose(id(src(f())), f()), f()),
        Equation::new("right_id", compose(f(), id(tgt(f()))), f()),
        Equation::new(
            "assoc",
            compose(compose(f(), g()), h()),
            compose(f(), compose(g(), h())),
        ),
        Equation::new("inv_src", src(inverse(f())), tgt(f())),
        Equation::new("inv_tgt", tgt(inverse(f())), src(f())),
        Equation::new("left_inv", compose(inverse(f()), f()), id(tgt(f()))),
        Equation::new("right_inv", compose(f(), inverse(f())), id(src(f()))),
    ];

    Theory::new("Groupoid", sorts, ops, eqs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groupoid_theory_shape() {
        let th = theory();
        assert_eq!(&*th.name, "Groupoid");
        for s in [OBJ, MOR] {
            assert!(th.has_sort(s), "missing sort {s}");
        }
        for o in [SRC_OP, TGT_OP, ID_OP, COMPOSE_OP, INVERSE_OP] {
            assert!(th.has_op(o), "missing op {o}");
        }
        let eq_names: Vec<&str> = th.eqs.iter().map(|e| e.name.as_ref()).collect();
        for name in [
            "id_src",
            "id_tgt",
            "left_id",
            "right_id",
            "assoc",
            "inv_src",
            "inv_tgt",
            "left_inv",
            "right_inv",
        ] {
            assert!(eq_names.contains(&name), "missing equation: {name}");
        }
    }
}
