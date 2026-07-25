//! The theory of small categories as a [`panproto_gat::Theory`].
//!
//! A small category has objects, morphisms with source and target, an identity
//! morphism for every object, and associative composition for morphisms whose
//! adjacent endpoints match. The Panproto signature has simple `Obj` and `Mor`
//! sorts, so it cannot express the dependent family `Mor(a, b)` directly.
//! [`crate::laws::check_category_model`] supplies that missing typing judgment:
//! it evaluates composition equations only for composable finite-carrier
//! assignments and verifies that composition is undefined everywhere else.

use panproto_gat::{Equation, Operation, Sort, SortExpr, Term, Theory};

/// Sort name for category objects.
pub const OBJ: &str = "Obj";

/// Sort name for category morphisms.
pub const MOR: &str = "Mor";

/// Operation name for the source map.
pub const SRC_OP: &str = "src";

/// Operation name for the target map.
pub const TGT_OP: &str = "tgt";

/// Operation name for the identity constructor.
pub const ID_OP: &str = "id";

/// Operation name for partial typed composition.
pub const COMPOSE_OP: &str = "compose";

/// Build the canonical theory of small categories.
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
            mor,
        ),
    ];

    let f = || Term::var("f");
    let g = || Term::var("g");
    let h = || Term::var("h");
    let a = || Term::var("a");
    let src = |x: Term| Term::app(SRC_OP, vec![x]);
    let tgt = |x: Term| Term::app(TGT_OP, vec![x]);
    let id = |x: Term| Term::app(ID_OP, vec![x]);
    let compose = |x: Term, y: Term| Term::app(COMPOSE_OP, vec![x, y]);

    let equations = vec![
        Equation::new("id_src", src(id(a())), a()),
        Equation::new("id_tgt", tgt(id(a())), a()),
        Equation::new("compose_src", src(compose(f(), g())), src(f())),
        Equation::new("compose_tgt", tgt(compose(f(), g())), tgt(g())),
        Equation::new("left_id", compose(id(src(f())), f()), f()),
        Equation::new("right_id", compose(f(), id(tgt(f()))), f()),
        Equation::new(
            "assoc",
            compose(compose(f(), g()), h()),
            compose(f(), compose(g(), h())),
        ),
    ];

    Theory::new("Category", sorts, ops, equations)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn category_theory_has_the_complete_signature() {
        let theory = theory();
        assert_eq!(&*theory.name, "Category");
        for sort in [OBJ, MOR] {
            assert!(theory.has_sort(sort), "missing sort {sort}");
        }
        for operation in [SRC_OP, TGT_OP, ID_OP, COMPOSE_OP] {
            assert!(theory.has_op(operation), "missing operation {operation}");
        }
        let names: Vec<&str> = theory
            .eqs
            .iter()
            .map(|equation| equation.name.as_ref())
            .collect();
        for equation in [
            "id_src",
            "id_tgt",
            "compose_src",
            "compose_tgt",
            "left_id",
            "right_id",
            "assoc",
        ] {
            assert!(names.contains(&equation), "missing equation {equation}");
        }
    }
}
