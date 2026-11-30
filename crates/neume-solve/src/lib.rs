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

mod anytime;
mod anytime_control;
mod csp;
mod domain;
mod interface;
mod objective;
mod optimize;
mod plan;
mod propagate;
mod refine;
mod schema;
mod search;
mod template;

pub use anytime::{
    AnytimeError, AnytimeHandle, AnytimeObjective, AnytimeSolver, ConstraintId, Edit,
    PublishedIncumbent,
};
pub use anytime_control::{AnytimeControl, AnytimeWorker, anytime_control};
pub use csp::{Assignment, ConstraintInstance, PostError, ScoreCsp, SolutionIter, VarMeta};
pub use domain::{Dom, DomStore, Trail, TrailEntry, TrailMark, VarId};
pub use interface::{
    EqualBinding, FirstChildEqualBinding, InterfaceBinding, InterfaceBindingId,
    InterfaceBindingRegistry, NeighborWithinBinding,
};
pub use objective::{ObjectiveEvalError, ObjectiveEvaluator};
pub use optimize::{CoolingSchedule, OptResult, Optimality, OptimizeError, Optimizer, optimize};
pub use plan::{
    AnchorRef, Explore, ObjectiveId, RestartSchedule, RuleSetId, SearchPlan, ValOrder, VarOrder,
};
pub use propagate::{
    AllDifferent, Element, InDomainAtTick, Inconsistent, LinearInterval, PropOutcome, Propagator,
    TableCell, TableWindow, propagate_fixpoint,
};
pub use refine::{
    ChainSolution, ChainSolutionIter, ElaborationRule, ElaborationRuleId, ElaborationRuleRegistry,
    LevelSolution, LevelSpec, ParentSlotId, RefineError, RefinementProblem, ShapeEnum,
    TemplateSource, flatten_hierarchy, refine, refine_with_context, solve_chain,
    solve_chain_from_domains, solve_chain_with_context, solve_first_chain,
    solve_first_chain_from_domains, solve_first_chain_with_context, to_hierarchy,
};
pub use schema::{ConstraintRegistry, ConstraintSchema, PropagatorKind, RuleId, SchemaError};
pub use search::{Engine, SearchError, compose_voice_seed};
pub use template::{FieldKind, PatternTemplate, Slot, SlotValue, VarSpec, VoiceTemplate};
