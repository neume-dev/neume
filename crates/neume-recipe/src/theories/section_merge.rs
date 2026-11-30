//! A checked bundle section and merge homomorphism, presented as a
//! [`panproto_gat::Theory`].
//!
//! This is a two-sorted algebra, not a categorical fibration. It contains no
//! categories, arrow map, or universal factorization property.
//!
//! Four operations and two equations are represented:
//!
//! - `lift : Genre -> Bundle` builds the bundle for a Genre by resolving each
//!   axis recipe name to its registered categorical instance.
//! - `project : Bundle -> Genre` forgets the resolved instances and returns
//!   the underlying Genre metadata.
//! - `merge_genre : (Genre, Genre) -> Genre` combines genre metadata using
//!   the instance's declared merge policy.
//! - `merge_bundle : (Bundle, Bundle) -> Bundle` is the corresponding
//!   operation on resolved bundles.
//!
//! Axioms:
//!
//! - `section_retraction`: `project(lift(g)) = g`.
//! - `merge_preservation`:
//!   `lift(merge_genre(g1, g2)) = merge_bundle(lift(g1), lift(g2))`.
//!
//! # Encoding
//!
//! Sorts: `Genre`, `Bundle`.
//! Operations: `lift : Genre -> Bundle`, `project : Bundle -> Genre`,
//! `merge_genre : (Genre, Genre) -> Genre`,
//! `merge_bundle : (Bundle, Bundle) -> Bundle`.
//! Equations: `section_retraction`, `merge_preservation`.

use panproto_gat::{Equation, Operation, Sort, SortExpr, Term, Theory};

/// Sort name for genre metadata.
pub const GENRE: &str = "Genre";
/// Sort name for resolved bundles.
pub const BUNDLE: &str = "Bundle";

/// Bundle-construction section.
pub const LIFT_OP: &str = "lift";
/// Metadata projection.
pub const PROJECT_OP: &str = "project";
/// Genre merge.
pub const MERGE_GENRE_OP: &str = "merge_genre";
/// Bundle merge.
pub const MERGE_BUNDLE_OP: &str = "merge_bundle";

/// Build the canonical bundle-section merge theory.
#[must_use]
pub fn theory() -> Theory {
    let genre = SortExpr::app(GENRE, Vec::new());
    let bundle = SortExpr::app(BUNDLE, Vec::new());

    let sorts = vec![Sort::simple(GENRE), Sort::simple(BUNDLE)];

    let ops = vec![
        Operation::unary(LIFT_OP, "g", genre.clone(), bundle.clone()),
        Operation::unary(PROJECT_OP, "b", bundle.clone(), genre.clone()),
        Operation::new(
            MERGE_GENRE_OP,
            vec![("a".into(), genre.clone()), ("b".into(), genre.clone())],
            genre,
        ),
        Operation::new(
            MERGE_BUNDLE_OP,
            vec![("a".into(), bundle.clone()), ("b".into(), bundle.clone())],
            bundle,
        ),
    ];

    let lift = |g: Term| Term::app(LIFT_OP, vec![g]);
    let project = |b: Term| Term::app(PROJECT_OP, vec![b]);
    let merge_genre = |a: Term, b: Term| Term::app(MERGE_GENRE_OP, vec![a, b]);
    let merge_bundle = |a: Term, b: Term| Term::app(MERGE_BUNDLE_OP, vec![a, b]);
    let g = || Term::var("g");
    let g1 = || Term::var("g1");
    let g2 = || Term::var("g2");

    let eqs = vec![
        Equation::new("section_retraction", project(lift(g())), g()),
        Equation::new(
            "merge_preservation",
            lift(merge_genre(g1(), g2())),
            merge_bundle(lift(g1()), lift(g2())),
        ),
    ];

    Theory::new("BundleSectionMerge", sorts, ops, eqs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn section_merge_theory_shape() {
        let th = theory();
        assert_eq!(&*th.name, "BundleSectionMerge");
        for s in [GENRE, BUNDLE] {
            assert!(th.has_sort(s), "missing sort {s}");
        }
        for op in [LIFT_OP, PROJECT_OP, MERGE_GENRE_OP, MERGE_BUNDLE_OP] {
            assert!(th.has_op(op), "missing op {op}");
        }
        let eq_names: Vec<&str> = th.eqs.iter().map(|e| e.name.as_ref()).collect();
        for n in ["section_retraction", "merge_preservation"] {
            assert!(eq_names.contains(&n), "missing equation {n}");
        }
    }
}
