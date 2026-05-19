//! The theory of section metadata as a right-biased monoid.
//!
//! Sorts: `Metadata`.
//! Operations: `empty : Metadata`, `merge : (Metadata, Metadata) ->
//! Metadata`.
//! Equations: monoid laws (left identity, right identity, associativity).
//!
//! The right-biased convention (later writes override earlier ones)
//! does not affect the algebraic shape: the `Last` semigroup on
//! `Option<String>` is associative and has `None` as identity,
//! independently of which side "wins" on a non-conflicting field.
//! [`neume_core::SectionMetadata::merge`] is the carrier.

use panproto_gat::{Equation, Operation, Sort, SortExpr, Term, Theory};

/// Sort name for the metadata carrier.
pub const METADATA: &str = "Metadata";

/// Operation name for the identity metadata.
pub const EMPTY_OP: &str = "empty";

/// Operation name for the right-biased merge.
pub const MERGE_OP: &str = "merge";

/// Build the canonical SectionMetadata theory.
#[must_use]
pub fn theory() -> Theory {
    let metadata = SortExpr::app(METADATA, Vec::new());
    let sorts = vec![Sort::simple(METADATA)];
    let ops = vec![
        Operation::nullary(EMPTY_OP, metadata.clone()),
        Operation::new(
            MERGE_OP,
            vec![
                ("a".into(), metadata.clone()),
                ("b".into(), metadata.clone()),
            ],
            metadata.clone(),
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

    Theory::new("SectionMetadata", sorts, ops, eqs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn section_metadata_theory_has_expected_shape() {
        let th = theory();
        assert_eq!(&*th.name, "SectionMetadata");
        assert!(th.has_sort(METADATA));
        assert!(th.has_op(EMPTY_OP));
        assert!(th.has_op(MERGE_OP));
        let names: Vec<&str> = th.eqs.iter().map(|e| e.name.as_ref()).collect();
        for ax in ["left_identity", "right_identity", "associativity"] {
            assert!(names.contains(&ax), "missing axiom: {ax}");
        }
    }
}
