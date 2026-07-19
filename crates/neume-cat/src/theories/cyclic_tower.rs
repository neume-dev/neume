//! The theory of two-level cyclic towers (Z/mZ → Z/nZ with n | m) as a
//! [`panproto_gat::Theory`].
//!
//! A *cyclic tower* in our sense is a sequence of cyclic groups linked by
//! divisibility-preserving quotient maps:
//!
//! ```text
//! Z/n_k Z  --q_{k-1}--  Z/n_{k-1} Z  --q_{k-2}--  ...  --q_1--  Z/n_1 Z
//! ```
//!
//! where `n_{i+1}` divides `n_i` and each `q_i: Z/n_i Z -> Z/n_{i+1} Z` is the
//! canonical surjective group homomorphism `x -> x mod n_{i+1}`. This models
//! nested cyclic metric structures: gamelan gong/kenong/kethuk, tala anga
//! subdivisions, usul vurus, the western metric tower bar/beat/division.
//!
//! For the panproto-gat presentation we encode the *two-level* case
//! (`Z/m -> Z/n` with `n | m`) as the theory `CyclicTower2`; the general
//! `k`-level case is the iterated colimit of two-level towers and is therefore
//! captured by the Colimit theory in [`super::colimit`] applied to a chain of
//! `CyclicTower2` instances. The Rust trait surface exposes the full `k`-level
//! tower for ergonomic use; `check_model` is performed on individual two-level
//! steps and on the chain composition.
//!
//! Sorts: `Top`, `Bot` (the two cyclic groups).
//! Operations:
//!   - `id_top : Top`, `id_bot : Bot`
//!   - `op_top : (Top, Top) -> Top`, `op_bot : (Bot, Bot) -> Bot`
//!   - `inv_top : Top -> Top`, `inv_bot : Bot -> Bot`
//!   - `q : Top -> Bot` (the quotient map)
//! Equations: each sort has the full group axioms, plus the homomorphism
//! laws for `q`:
//!   - `q_id`: `q(id_top()) = id_bot()`
//!   - `q_op`: `q(op_top(a, b)) = op_bot(q(a), q(b))`
//! These two are equivalent to `q` preserving inverses since
//! `q(inv_top(a)) = inv_bot(q(a))` is derivable from `q_id` and `q_op`.

use panproto_gat::{Equation, Operation, Sort, SortExpr, Term, Theory};

/// Sort name for the top (longer) cyclic group.
pub const TOP: &str = "Top";

/// Sort name for the bottom (shorter) cyclic group.
pub const BOT: &str = "Bot";

/// Identity operation at the top level.
pub const ID_TOP_OP: &str = "id_top";

/// Identity operation at the bottom level.
pub const ID_BOT_OP: &str = "id_bot";

/// Binary operation at the top level.
pub const OP_TOP_OP: &str = "op_top";

/// Binary operation at the bottom level.
pub const OP_BOT_OP: &str = "op_bot";

/// Inverse at the top level.
pub const INV_TOP_OP: &str = "inv_top";

/// Inverse at the bottom level.
pub const INV_BOT_OP: &str = "inv_bot";

/// Quotient map.
pub const QUOTIENT_OP: &str = "q";

/// Build the canonical two-level cyclic tower theory.
#[must_use]
pub fn theory() -> Theory {
    let top = SortExpr::app(TOP, Vec::new());
    let bot = SortExpr::app(BOT, Vec::new());

    let sorts = vec![Sort::simple(TOP), Sort::simple(BOT)];

    let ops = vec![
        Operation::nullary(ID_TOP_OP, top.clone()),
        Operation::nullary(ID_BOT_OP, bot.clone()),
        Operation::new(
            OP_TOP_OP,
            vec![("a".into(), top.clone()), ("b".into(), top.clone())],
            top.clone(),
        ),
        Operation::new(
            OP_BOT_OP,
            vec![("a".into(), bot.clone()), ("b".into(), bot.clone())],
            bot.clone(),
        ),
        Operation::unary(INV_TOP_OP, "a", top.clone(), top.clone()),
        Operation::unary(INV_BOT_OP, "a", bot.clone(), bot.clone()),
        Operation::unary(QUOTIENT_OP, "a", top, bot),
    ];

    let id_top = || Term::app(ID_TOP_OP, vec![]);
    let id_bot = || Term::app(ID_BOT_OP, vec![]);
    let op_top = |a: Term, b: Term| Term::app(OP_TOP_OP, vec![a, b]);
    let op_bot = |a: Term, b: Term| Term::app(OP_BOT_OP, vec![a, b]);
    let inv_top = |a: Term| Term::app(INV_TOP_OP, vec![a]);
    let inv_bot = |a: Term| Term::app(INV_BOT_OP, vec![a]);
    let q = |a: Term| Term::app(QUOTIENT_OP, vec![a]);
    let x = || Term::var("x");
    let y = || Term::var("y");
    let z = || Term::var("z");

    let eqs = vec![
        // Top-level group axioms.
        Equation::new("top_left_id", op_top(id_top(), x()), x()),
        Equation::new("top_right_id", op_top(x(), id_top()), x()),
        Equation::new(
            "top_assoc",
            op_top(op_top(x(), y()), z()),
            op_top(x(), op_top(y(), z())),
        ),
        Equation::new("top_left_inv", op_top(inv_top(x()), x()), id_top()),
        Equation::new("top_right_inv", op_top(x(), inv_top(x())), id_top()),
        // Bottom-level group axioms.
        Equation::new("bot_left_id", op_bot(id_bot(), x()), x()),
        Equation::new("bot_right_id", op_bot(x(), id_bot()), x()),
        Equation::new(
            "bot_assoc",
            op_bot(op_bot(x(), y()), z()),
            op_bot(x(), op_bot(y(), z())),
        ),
        Equation::new("bot_left_inv", op_bot(inv_bot(x()), x()), id_bot()),
        Equation::new("bot_right_inv", op_bot(x(), inv_bot(x())), id_bot()),
        // Quotient is a group homomorphism.
        Equation::new("q_preserves_id", q(id_top()), id_bot()),
        Equation::new(
            "q_preserves_op",
            q(op_top(x(), y())),
            op_bot(q(x()), q(y())),
        ),
    ];

    Theory::new("CyclicTower2", sorts, ops, eqs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cyclic_tower_theory_shape() {
        let th = theory();
        assert_eq!(&*th.name, "CyclicTower2");
        for s in [TOP, BOT] {
            assert!(th.has_sort(s));
        }
        for o in [
            ID_TOP_OP,
            ID_BOT_OP,
            OP_TOP_OP,
            OP_BOT_OP,
            INV_TOP_OP,
            INV_BOT_OP,
            QUOTIENT_OP,
        ] {
            assert!(th.has_op(o), "missing op {o}");
        }
        let eq_names: Vec<&str> = th.eqs.iter().map(|e| e.name.as_ref()).collect();
        for name in ["top_assoc", "bot_assoc", "q_preserves_id", "q_preserves_op"] {
            assert!(eq_names.contains(&name));
        }
    }
}
