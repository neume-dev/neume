//! # neume-cat
//!
//! Categorical and algebraic primitives for neume. Law evidence is explicit:
//!
//! 1. Rust traits in [`traits`] define runtime domains and operations.
//! 2. Pure bounded checkers retain exact law names and witnesses.
//! 3. [`panproto_gat::Theory`] values in [`theories`] encode first-order
//!    equational fragments where that presentation is faithful.
//! 4. [`registration`] retains the exact complete, bounded, sampled, or
//!    infinite verification boundary.
//!
//! Bundled mathematical realisations live in [`instances`]. None of the instances are
//! cultural; they are mathematical objects (`Z12`, `Zn`, `NShruti<N>`, free abelian
//! lattices, free products, the temporal-media / wiring-diagram / multi-pattern
//! operads). Specific musical conventions (Carnatic, Maqam, gamelan, ...) live in
//! user-authored `.neu` genres that bind to these instances.
//!
//! GAT-backed implementations use bridge functions in [`laws`]. Category,
//! projection, realization, correspondence, and operad claims use their
//! dedicated pure checkers. Passing a finite check proves exactly the named
//! laws over the declared assignments; it is global only for a complete
//! finite carrier.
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
pub mod operad;
pub mod projection;
pub mod realization_lift;
pub mod realization_preservation;
pub mod registration;
pub mod theories;
pub mod traits;

pub use operad::{ColoredOperad, OperationProfile};
pub use traits::{
    AbelianGroup, Applicative, Category, Coalgebra, Comonad, CyclicTower,
    DistributiveWeightedPathAlgebra, Functor, Gis, Group, GroupAction, Groupoid, Monad, Operad,
    UnderlyingCategory, WeightedPathAlgebra,
};
