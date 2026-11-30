//! Deterministic objective-guided steering over ordinary neume expressions.
//!
//! A [`Genome`] identifies typed mutation sites in a voice body. Search
//! strategies substitute those sites, run the existing DSL scheduler, and
//! score the resulting voice map through [`neume_analysis::score`]. Winners
//! remain ordinary [`neume_dsl::Expr`] values and can be emitted as editable
//! DSL source.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod genome;
pub mod steer;

pub use genome::{ExprPath, Genome, GenomeError, Knob, KnobValue};
pub use steer::{
    SearchSpec, SteerError, SteerReport, Strategy, steer, steer_genome, try_steer, try_steer_genome,
};
