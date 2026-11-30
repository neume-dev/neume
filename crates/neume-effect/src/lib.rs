//! # neume-effect
//!
//! Effect Theory + sequential free-term + Handler trait for neume's DSL.
//!
//! Provides a shared effect vocabulary and a [`Term`] free-term encoding over
//! [`panproto_gat::ModelValue`] results, parameterized by [`Handler`].
//! Handlers can wrap the schedule, transform, bridge, schema, and kernel
//! interpreters while preserving their domain-specific result types.
//!
//! The Effect signature has nine families:
//!
//! - `sched`: scheduling operations (advance tick, emit event).
//! - `transform`: transform application.
//! - `bridge`: recipe-bridge application.
//! - `schema`: denote-to-schema (panproto Schema emission).
//! - `kernel`: improv kernel evaluation (free-monad bookkeeping).
//! - `recipe`: recipe-registry lookup.
//! - `bus`: bus routing.
//! - `param`: parameter automation, either a whole-piece constant or a
//!   piecewise-constant value over tick ranges.
//! - `rand`: reproducible random draws with record/replay support.
//!
//! Each effect family is a sort in the [`effect_theory`]. The effect theory is
//! a signature, not a monad certificate. [`Term`]'s left identity, right
//! identity, and associativity are checked extensionally over bounded
//! multi-effect programs with [`observe`] and [`ScriptedHandler`].

#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod bridge_handler;
pub mod effect;
pub mod handler;
pub mod kernel_handler;
pub mod param;
pub mod param_handler;
pub mod sched_handler;
pub mod term;
pub mod transform_handler;

pub use bridge_handler::BridgeHandler;
pub use effect::{Effect, EffectFamily, EffectKind, effect_theory};
pub use handler::{
    Chain, EffectTraceEntry, FamilyHandler, Handler, HandlerError, NeverHandler, RandHandler,
    RecordingHandler, ReplayHandler, ScriptedHandler, ScriptedResponse, TermObservation,
    TracingHandler, observe, run, run_with_observer,
};
pub use kernel_handler::KernelHandler;
pub use param::{
    ParamAutomation, ParamError, ParamSegment, TickRange as ParamTickRange, neume_effect_protocol,
    param_automation_schema, param_segment_schema, param_theory, tick_range_schema,
};
pub use param_handler::{ParamHandler, ParamValue};
pub use sched_handler::SchedHandler;
pub use term::Term;
pub use transform_handler::TransformHandler;
