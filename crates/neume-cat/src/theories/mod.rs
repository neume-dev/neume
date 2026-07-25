//! [`panproto_gat::Theory`] declarations for the categorical primitives.
//!
//! Every theory in this module is paired with a Rust trait in [`crate::traits`].
//! The theory holds the axioms (equations); the trait holds the runtime carrier.
//! The bridge between them is [`panproto_gat::check_model`], which evaluates each
//! equation on every assignment drawn from a model's carrier set and reports
//! violations. Tests in [`crate::laws`] register a [`panproto_gat::Model`] backed
//! by each Rust impl and run `check_model` on a finite sub-carrier; a passing
//! check is the mathematical contract that the trait satisfies the theory.

pub mod applicative;
pub mod articulation;
pub mod boolean_algebra;
pub mod category;
pub mod coalgebra;
pub mod comonad;
pub mod cyclic_tower;
pub mod default_merge;
pub mod dynamics;
pub mod ensemble_operad;
pub mod functor;
pub mod gis;
pub mod group;
pub mod group_action;
pub mod groupoid;
pub mod lattice;
pub mod monad;
pub mod perf_log;
pub mod query_pattern;
pub mod sample_bank;
pub mod schedule_delta;
pub mod section_metadata;
pub mod signal;
pub mod temporal_media_algebra;
pub mod time_pattern;
pub mod timeline_meter;
pub mod weighted_path;
