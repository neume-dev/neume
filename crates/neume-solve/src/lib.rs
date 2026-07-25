//! Finite-domain constraint solving for partially specified musical scores.
//!
//! The crate is deliberately surface-independent. [`PatternTemplate`] carries
//! fixed values and finite-domain holes, [`ScoreCsp`] posts style-neutral
//! propagators over those holes, and solved assignments realize through
//! `neume_core::Pattern::from_events`. Constraint schemas are also represented
//! as `panproto_gat::Theory` values so every emitted solution can be certified
//! through panproto's public model checker.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod csp;
mod domain;
mod propagate;
mod schema;
mod template;

pub use csp::{Assignment, ConstraintInstance, PostError, ScoreCsp, SolutionIter, VarMeta};
pub use domain::{Dom, DomStore, Trail, TrailEntry, TrailMark, VarId};
pub use propagate::{
    AllDifferent, Element, InDomainAtTick, Inconsistent, LinearInterval, PropOutcome, Propagator,
    TableCell, TableWindow, propagate_fixpoint,
};
pub use schema::{ConstraintRegistry, ConstraintSchema, PropagatorKind, RuleId, SchemaError};
pub use template::{FieldKind, PatternTemplate, Slot, SlotValue, VarSpec, VoiceTemplate};
