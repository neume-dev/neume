//! The Grothendieck fibration over Genre, presented as a
//! [`panproto_gat::Theory`].
//!
//! # Theoretical setup
//!
//! A *Grothendieck fibration* `p : E → B` is a functor whose strict structure
//! lets one *lift* a base arrow `f : b₁ → b₂` to a *cartesian* arrow above it.
//! In our case the base `B` is the category of Genres (objects are Genre
//! values; the only arrow we care about for now is identity, plus the
//! three-way pushout described below) and the total category `E` is the
//! category of *bundles* (resolved per-axis trait-object collections).
//!
//! Three operations and two equations:
//!
//! - `lift : Genre -> Bundle` builds the bundle for a Genre by resolving each
//!   axis recipe name to its registered categorical instance.
//! - `project : Bundle -> Genre` forgets the resolved instances and returns
//!   the underlying Genre metadata.
//! - `pushout : (Genre, Genre) -> Genre` is the canonical three-way merge
//!   from [`crate::theories::fibration::pushout`]-prototyping work (the
//!   `Pushout3` theory from `neume-cat::theories::colimit` lifted to the
//!   Genre carrier).
//! - `pushout_bundle : (Bundle, Bundle) -> Bundle` is the corresponding
//!   pushout in the total category.
//!
//! Axioms:
//!
//! - `round_trip`: `project(lift(g)) = g`. Lifting is a section of the
//!   forgetful projection — bundle construction is total information.
//! - `colimit_preservation`:
//!   `lift(pushout(g1, g2)) = pushout_bundle(lift(g1), lift(g2))`.
//!   The fibration is colimit-preserving on the Genre pushout, so a Genre
//!   composed by the user from two sub-Genres has the bundle the user would
//!   have constructed by lifting each sub-Genre separately and composing in
//!   the total category. This is the categorical sentence that makes the
//!   neume-recipe registry a true fibration rather than an ad-hoc registry.
//!
//! # Encoding
//!
//! Sorts: `Genre`, `Bundle`.
//! Operations: `lift : Genre -> Bundle`, `project : Bundle -> Genre`,
//! `pushout : (Genre, Genre) -> Genre`,
//! `pushout_bundle : (Bundle, Bundle) -> Bundle`.
//! Equations: `round_trip`, `colimit_preservation`.

use panproto_gat::{Equation, Operation, Sort, SortExpr, Term, Theory};

/// Sort name for the base of the fibration.
pub const GENRE: &str = "Genre";
/// Sort name for the total category.
pub const BUNDLE: &str = "Bundle";

/// Lift operation.
pub const LIFT_OP: &str = "lift";
/// Forgetful projection.
pub const PROJECT_OP: &str = "project";
/// Pushout in the base (Genre).
pub const PUSHOUT_OP: &str = "pushout";
/// Pushout in the total category (Bundle).
pub const PUSHOUT_BUNDLE_OP: &str = "pushout_bundle";

/// Build the canonical fibration theory.
#[must_use]
pub fn theory() -> Theory {
    let genre = SortExpr::app(GENRE, Vec::new());
    let bundle = SortExpr::app(BUNDLE, Vec::new());

    let sorts = vec![Sort::simple(GENRE), Sort::simple(BUNDLE)];

    let ops = vec![
        Operation::unary(LIFT_OP, "g", genre.clone(), bundle.clone()),
        Operation::unary(PROJECT_OP, "b", bundle.clone(), genre.clone()),
        Operation::new(
            PUSHOUT_OP,
            vec![("a".into(), genre.clone()), ("b".into(), genre.clone())],
            genre,
        ),
        Operation::new(
            PUSHOUT_BUNDLE_OP,
            vec![("a".into(), bundle.clone()), ("b".into(), bundle.clone())],
            bundle,
        ),
    ];

    let lift = |g: Term| Term::app(LIFT_OP, vec![g]);
    let project = |b: Term| Term::app(PROJECT_OP, vec![b]);
    let pushout = |a: Term, b: Term| Term::app(PUSHOUT_OP, vec![a, b]);
    let pushout_bundle = |a: Term, b: Term| Term::app(PUSHOUT_BUNDLE_OP, vec![a, b]);
    let g = || Term::var("g");
    let g1 = || Term::var("g1");
    let g2 = || Term::var("g2");

    let eqs = vec![
        Equation::new("round_trip", project(lift(g())), g()),
        Equation::new(
            "colimit_preservation",
            lift(pushout(g1(), g2())),
            pushout_bundle(lift(g1()), lift(g2())),
        ),
    ];

    Theory::new("Fibration", sorts, ops, eqs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fibration_theory_shape() {
        let th = theory();
        assert_eq!(&*th.name, "Fibration");
        for s in [GENRE, BUNDLE] {
            assert!(th.has_sort(s), "missing sort {s}");
        }
        for op in [LIFT_OP, PROJECT_OP, PUSHOUT_OP, PUSHOUT_BUNDLE_OP] {
            assert!(th.has_op(op), "missing op {op}");
        }
        let eq_names: Vec<&str> = th.eqs.iter().map(|e| e.name.as_ref()).collect();
        for n in ["round_trip", "colimit_preservation"] {
            assert!(eq_names.contains(&n), "missing equation {n}");
        }
    }
}
