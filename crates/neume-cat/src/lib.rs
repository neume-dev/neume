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
//! by the bridge functions in [`laws`] (`check_group_model`, `check_monoid_model`,
//! and the other `check_*_model` helpers), which run [`panproto_gat::check_model`]
//! over a supplied finite carrier. The crate's tests certify these bridges
//! on exhaustive finite carriers, and `laws::check_group_model` is
//! additionally exercised on property-generated sub-carriers of `Zn`, so the
//! trait and the theory cannot drift.
//!
//! Weighted-path costs in [`instances::weighted_path`] keep hard
//! infeasibility distinct from exact finite vector costs. Their base theory
//! claims two compatible monoids; only translation-invariant ordering policies
//! opt into the stronger idempotent-semiring theory.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod correspondence;
pub mod instances;
pub mod law_test;
pub mod laws;
pub mod projection;
pub mod realization_lift;
pub mod realization_preservation;
pub mod registration;
pub mod theories;
pub mod traits;

pub use traits::{
    AbelianGroup, Applicative, Category, Coalgebra, Comonad, CyclicTower,
    DistributiveWeightedPathAlgebra, Functor, Gis, Group, GroupAction, Groupoid, Monad, Operad,
    UnderlyingCategory, WeightedPathAlgebra,
};
