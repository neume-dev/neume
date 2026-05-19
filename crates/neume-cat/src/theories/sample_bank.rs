//! The theory of sample-bank resolution: an algebra of finite partial
//! maps from `(Bank, Name)` pairs to MIDI pitches.
//!
//! Sorts: `Resolver`, `Ref`, `Pitch`.
//! Operations:
//!
//! * `empty : Resolver` — the everywhere-undefined resolver.
//! * `insert : (Bank, Name, Pitch, Resolver) -> Resolver` — extend
//!   a resolver with one new mapping.
//! * `merge : (Resolver, Resolver) -> Resolver` — right-biased union
//!   (the right operand's entries override the left's on conflicting
//!   keys). Forms a monoid with `empty`.
//!
//! Equations: monoid laws on `merge`/`empty`. Insertion commutes with
//! merge under disjoint-key restriction, but the unconditional
//! equation we record here is the merge-monoid; the disjoint-key
//! commutation is enforced operationally.

use panproto_gat::{Equation, Operation, Sort, SortExpr, Term, Theory};

/// Sort name for the resolver carrier.
pub const RESOLVER: &str = "Resolver";

/// Operation name for the empty resolver.
pub const EMPTY_OP: &str = "empty";

/// Operation name for the merge.
pub const MERGE_OP: &str = "merge";

/// Build the canonical SampleBankResolver theory.
#[must_use]
pub fn theory() -> Theory {
    let resolver = SortExpr::app(RESOLVER, Vec::new());
    let sorts = vec![Sort::simple(RESOLVER)];
    let ops = vec![
        Operation::nullary(EMPTY_OP, resolver.clone()),
        Operation::new(
            MERGE_OP,
            vec![
                ("a".into(), resolver.clone()),
                ("b".into(), resolver.clone()),
            ],
            resolver.clone(),
        ),
    ];

    let empty = || Term::app(EMPTY_OP, vec![]);
    let merge = |a: Term, b: Term| Term::app(MERGE_OP, vec![a, b]);
    let x = || Term::var("x");
    let y = || Term::var("y");
    let z = || Term::var("z");

    let eqs = vec![
        Equation::new("left_identity", merge(empty(), x()), x()),
        Equation::new("right_identity", merge(x(), empty()), x()),
        Equation::new(
            "associativity",
            merge(merge(x(), y()), z()),
            merge(x(), merge(y(), z())),
        ),
    ];

    Theory::new("SampleBankResolver", sorts, ops, eqs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_bank_theory_has_expected_shape() {
        let th = theory();
        assert_eq!(&*th.name, "SampleBankResolver");
        assert!(th.has_sort(RESOLVER));
        assert!(th.has_op(EMPTY_OP));
        assert!(th.has_op(MERGE_OP));
        let names: Vec<&str> = th.eqs.iter().map(|e| e.name.as_ref()).collect();
        for ax in ["left_identity", "right_identity", "associativity"] {
            assert!(names.contains(&ax), "missing axiom: {ax}");
        }
    }
}
