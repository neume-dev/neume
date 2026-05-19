//! # neume-cat
//!
//! Categorical primitives for neume. Each algebraic structure is presented two ways:
//!
//! 1. As a [`panproto_gat::Theory`] in [`theories`] whose equations are the axioms.
//!    Verifying that a concrete realisation satisfies the axioms is a call to
//!    [`panproto_gat::check_model`] against the theory and a [`panproto_gat::Model`].
//! 2. As a Rust trait in [`traits`] that captures the same surface in a type-checked,
//!    monomorphic form for direct use in neume's runtime carriers.
//!
//! Bundled mathematical realisations live in [`instances`]. None of the instances are
//! cultural; they are mathematical objects (`Z12`, `Zn`, `NShruti<N>`, free abelian
//! lattices, free products, the temporal-media / wiring-diagram / multi-pattern
//! operads). Specific musical conventions (Carnatic, Maqam, gamelan, ...) live in
//! user-authored `.neu` genres that bind to these instances.
//!
//! The two-presentation discipline lets neume use the trait surface for hot-path
//! runtime work while routing every algebraic claim through `check_model` for
//! mathematical verification. A trait impl is registered as a [`panproto_gat::Model`]
//! and the proptest law harness in [`laws`] (feature `laws`) calls `check_model` on
//! property-test-generated sub-carriers, so the trait and the theory cannot drift.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod theories;
pub mod traits;
pub mod instances;
pub mod laws;

pub use traits::{
    AbelianGroup, Applicative, Coalgebra, Comonad, CyclicTower, Functor, Gis, Group, GroupAction,
    Groupoid, Monad, Operad,
};
