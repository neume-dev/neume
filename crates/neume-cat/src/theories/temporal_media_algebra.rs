//! The one-sorted temporal-media algebra as a [`panproto_gat::Theory`].
//!
//! This first-order theory describes two binary operations over one media
//! carrier:
//!
//! - `seq(a, b)`: play `a` then `b` (sequential composition `:+:` in HSoM).
//! - `par(a, b)`: play `a` and `b` simultaneously (parallel composition `:=:`).
//!
//! The defining relations are:
//!
//! - `seq` is associative.
//! - `par` is associative and commutative.
//!
//! These equations describe an associative sequential operation and a
//! commutative associative parallel operation. They do not encode operadic
//! arity, identities, heterogeneous substitution, colors, or substitution
//! associativity. Those laws belong to [`crate::operad`].
//!
//! # Encoding
//!
//! Sort: `T` (a single sort of "media").
//! Operations:
//!
//!   - `leaf_a`, `leaf_b`, `leaf_c` : `T` (three distinct constants: the
//!     minimum number to make `par_comm` non-trivial)
//!   - `seq : (T, T) -> T`
//!   - `par : (T, T) -> T`
//!
//! Equations:
//!
//!   - `seq_assoc`: `seq(seq(x, y), z) = seq(x, seq(y, z))`
//!   - `par_assoc`: `par(par(x, y), z) = par(x, par(y, z))`
//!   - `par_comm`: `par(x, y) = par(y, x)`
//!
//! Three leaf generators are required because the commutativity axiom
//! `par(x, y) = par(y, x)` is vacuous on a single generator (everything is
//! itself); using three distinguishes `par(a, b)` from `par(a, c)` and forces
//! the model to handle the commutativity correctly across distinct values.

use panproto_gat::{Equation, Operation, Sort, SortExpr, Term, Theory};

/// Sort name for temporal-media trees.
pub const T_SORT: &str = "T";

/// First leaf generator.
pub const LEAF_A_OP: &str = "leaf_a";
/// Second leaf generator.
pub const LEAF_B_OP: &str = "leaf_b";
/// Third leaf generator.
pub const LEAF_C_OP: &str = "leaf_c";
/// Sequential composition operator.
pub const SEQ_OP: &str = "seq";
/// Parallel composition operator.
pub const PAR_OP: &str = "par";

/// Build the canonical temporal-media algebra theory.
#[must_use]
pub fn theory() -> Theory {
    let t = SortExpr::app(T_SORT, Vec::new());

    let sorts = vec![Sort::simple(T_SORT)];

    let ops = vec![
        Operation::nullary(LEAF_A_OP, t.clone()),
        Operation::nullary(LEAF_B_OP, t.clone()),
        Operation::nullary(LEAF_C_OP, t.clone()),
        Operation::new(
            SEQ_OP,
            vec![("a".into(), t.clone()), ("b".into(), t.clone())],
            t.clone(),
        ),
        Operation::new(
            PAR_OP,
            vec![("a".into(), t.clone()), ("b".into(), t.clone())],
            t,
        ),
    ];

    let seq = |a: Term, b: Term| Term::app(SEQ_OP, vec![a, b]);
    let par = |a: Term, b: Term| Term::app(PAR_OP, vec![a, b]);
    let x = || Term::var("x");
    let y = || Term::var("y");
    let z = || Term::var("z");

    let eqs = vec![
        Equation::new(
            "seq_assoc",
            seq(seq(x(), y()), z()),
            seq(x(), seq(y(), z())),
        ),
        Equation::new(
            "par_assoc",
            par(par(x(), y()), z()),
            par(x(), par(y(), z())),
        ),
        Equation::new("par_comm", par(x(), y()), par(y(), x())),
    ];

    Theory::new("TemporalMediaAlgebra", sorts, ops, eqs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temporal_media_algebra_theory_shape() {
        let th = theory();
        assert_eq!(&*th.name, "TemporalMediaAlgebra");
        for op in [LEAF_A_OP, LEAF_B_OP, LEAF_C_OP, SEQ_OP, PAR_OP] {
            assert!(th.has_op(op), "missing op {op}");
        }
        let eq_names: Vec<&str> = th.eqs.iter().map(|e| e.name.as_ref()).collect();
        for name in ["seq_assoc", "par_assoc", "par_comm"] {
            assert!(eq_names.contains(&name));
        }
    }
}
