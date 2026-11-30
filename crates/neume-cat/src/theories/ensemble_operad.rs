//! Equational theory for nesting ensemble-role operations.
//!
//! A concrete ensemble operation is a role-labelled tree whose open slots are
//! its operadic inputs. The binary `nest` operation substitutes the same inner
//! tree into every open slot. This uniform-substitution fragment is enough to
//! state the operad unit and associativity laws as ordinary equations, while
//! the Rust [`crate::traits::Operad`] implementation retains the full
//! heterogeneous substitution operation.

use panproto_gat::{Equation, Operation, Sort, SortExpr, Term, Theory};

/// Sort of role-labelled ensemble operations.
pub const OP_SORT: &str = "EnsembleOp";
/// One-slot operadic identity.
pub const ID_OP: &str = "ensemble_id";
/// Uniform substitution operation.
pub const NEST_OP: &str = "nest";

/// Build the ensemble-operad unit and associativity theory.
#[must_use]
pub fn theory() -> Theory {
    let op = SortExpr::app(OP_SORT, Vec::new());
    let sorts = vec![Sort::simple(OP_SORT)];
    let operations = vec![
        Operation::nullary(ID_OP, op.clone()),
        Operation::new(
            NEST_OP,
            vec![("outer".into(), op.clone()), ("inner".into(), op.clone())],
            op,
        ),
    ];
    let id = || Term::app(ID_OP, Vec::new());
    let nest = |outer: Term, inner: Term| Term::app(NEST_OP, vec![outer, inner]);
    let x = || Term::var("x");
    let y = || Term::var("y");
    let z = || Term::var("z");
    let equations = vec![
        Equation::new("left_unit", nest(id(), x()), x()),
        Equation::new("right_unit", nest(x(), id()), x()),
        Equation::new(
            "associativity",
            nest(nest(x(), y()), z()),
            nest(x(), nest(y(), z())),
        ),
    ];
    Theory::new("EnsembleOperad", sorts, operations, equations)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theory_exposes_unit_and_associativity() {
        let theory = theory();
        assert_eq!(&*theory.name, "EnsembleOperad");
        assert!(theory.has_op(ID_OP));
        assert!(theory.has_op(NEST_OP));
        let names = theory
            .eqs
            .iter()
            .map(|equation| equation.name.as_ref())
            .collect::<Vec<_>>();
        assert_eq!(names, ["left_unit", "right_unit", "associativity"]);
    }
}
