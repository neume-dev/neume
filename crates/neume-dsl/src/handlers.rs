//! DSL-level Handler implementations bridging the historical four
//! interpreters (schedule, lens, bridge, kernel) and the
//! denote-to-Schema layer to the unified Term/Handler discipline of
//! `neume-effect`.
//!
//! Each Handler accepts effects of a single `EffectFamily` and
//! dispatches them through the existing AST-walking interpreters
//! while keeping the rich result types (Schedule, Bridge, Schema,
//! kernel state) accessible via the handler's own state fields.
//! The returned `ModelValue` carries a status discriminant; the
//! caller reads the actual interpreter output from the handler
//! after `neume_effect::run` completes.
//!
//! # Mathematical content
//!
//! The five handlers (Sched, Lens, Bridge, Kernel, Schema) compose
//! into a single dispatch stack via `neume_effect::Chain`. Because
//! `Chain` is a monoid under fall-through with `NeverHandler` as
//! identity (witnessed in `neume-effect/tests/end_to_end.rs`), the
//! resulting DSL evaluation surface satisfies:
//!
//! - **Family disjointness**: each Handler accepts effects from
//!   exactly one family; effects from other families fall through
//!   to the next link of the chain.
//! - **Order independence**: any permutation of the five handlers in
//!   the chain produces the same per-family outputs (witnessed in
//!   `tests/handlers.rs`).
//! - **Observational equivalence with direct calls**: driving a
//!   Term through the chain produces the same Schedule, Schema,
//!   Bridge, and kernel state that a direct call to `schedule`,
//!   `denote`, `Bridge::from_lens`, or `interpret_kernel` would.

use std::collections::BTreeMap;

use neume_core::{MidiEvent, Pattern, ticks::Ticks};
use neume_effect::{Effect, EffectFamily, Handler, HandlerError};
use neume_lens::registry::{LensArg, LensCtx, LensRegistry};
use panproto_gat::ModelValue;
use panproto_schema::Schema;

use crate::ast::{HandlerClause, ImprovState, Program, Stmt};
use crate::bridge::{Bridge, BridgeError};
use crate::denote::{DenoteError, denote_impl};
use crate::kernel::{KernelError, Value as KernelValue, interpret_kernel_impl};
use crate::schedule::{Schedule, ScheduleError, schedule_impl};

// ---------------------------------------------------------------------------
// DslSchedHandler: drives `schedule::schedule(program)`.
// ---------------------------------------------------------------------------

/// Handler interpreting `EffectFamily::Sched` effects against the
/// production `schedule::schedule` interpreter.
///
/// Accepts one kind:
///
/// - `schedule_program`: invokes `schedule::schedule` on the
///   handler's bound `Program`. The resulting `Schedule` is stored
///   in `self.last_schedule`; the effect returns
///   `ModelValue::Str("ok")` on success.
pub struct DslSchedHandler<'a> {
    /// Reference to the program being scheduled.
    pub program: &'a Program,
    /// Latest Schedule produced by a `schedule_program` dispatch.
    pub last_schedule: Option<Schedule>,
    /// Latest ScheduleError captured when an internal dispatch
    /// failed. Read by [`crate::schedule::schedule`] when `run`
    /// surfaces a [`HandlerError`].
    pub last_error: Option<ScheduleError>,
}

impl<'a> DslSchedHandler<'a> {
    /// Construct a handler bound to `program`.
    #[must_use]
    pub fn new(program: &'a Program) -> Self {
        Self {
            program,
            last_schedule: None,
            last_error: None,
        }
    }
}

impl<'a> Handler for DslSchedHandler<'a> {
    fn handle(&mut self, effect: &Effect) -> Result<ModelValue, HandlerError> {
        if effect.family != EffectFamily::Sched {
            return Err(HandlerError::Rejected(format!(
                "DslSchedHandler rejects {:?}",
                effect.family
            )));
        }
        match effect.kind.as_str() {
            "schedule_program" => match schedule_impl(self.program) {
                Ok(sched) => {
                    self.last_schedule = Some(sched);
                    Ok(ModelValue::Str("ok".into()))
                }
                Err(e) => {
                    let msg = e.to_string();
                    self.last_error = Some(e);
                    Err(HandlerError::Rejected(msg))
                }
            },
            other => Err(HandlerError::Rejected(format!(
                "DslSchedHandler unknown kind: {other}"
            ))),
        }
    }
}

// ---------------------------------------------------------------------------
// DslLensHandler: dispatches to the panproto-lens registry.
// ---------------------------------------------------------------------------

/// Handler interpreting `EffectFamily::Lens` effects through the
/// `neume_lens::default_registry()` lens registry.
///
/// Accepts one kind:
///
/// - `apply`: with `args` as `ModelValue::Str(name)`, applies the
///   named lens to the handler's current pattern. Lens arguments
///   beyond the name must be configured by setting `args_for` before
///   the dispatch (a `BTreeMap<String, Vec<LensArg>>`).
///
/// The current pattern is held in `self.pattern` and mutated in
/// place on each dispatch. The returned `ModelValue::Int` is the
/// new pattern span in ticks.
pub struct DslLensHandler {
    /// The pattern being transformed.
    pub pattern: Pattern<MidiEvent>,
    /// Current pattern span (ticks).
    pub span: Ticks,
    /// Lens-application context.
    pub ctx: LensCtx,
    /// Per-lens-name argument vectors. Lookup by lens name; absent
    /// names dispatch with an empty argument slice.
    pub args_for: BTreeMap<String, Vec<LensArg>>,
    /// Backing registry (defaults to the workspace registry).
    pub registry: LensRegistry,
}

impl DslLensHandler {
    /// Construct from a starting pattern and span.
    #[must_use]
    pub fn new(pattern: Pattern<MidiEvent>, span: Ticks, ctx: LensCtx) -> Self {
        Self {
            pattern,
            span,
            ctx,
            args_for: BTreeMap::new(),
            registry: neume_lens::default_registry(),
        }
    }
}

impl Handler for DslLensHandler {
    fn handle(&mut self, effect: &Effect) -> Result<ModelValue, HandlerError> {
        if effect.family != EffectFamily::Lens {
            return Err(HandlerError::Rejected(format!(
                "DslLensHandler rejects {:?}",
                effect.family
            )));
        }
        if effect.kind != "apply" {
            return Err(HandlerError::Rejected(format!(
                "DslLensHandler unknown kind: {}",
                effect.kind
            )));
        }
        let name = match &effect.args {
            ModelValue::Str(s) => s.clone(),
            _ => {
                return Err(HandlerError::Rejected(
                    "lens apply: expected Str args (lens name)".into(),
                ));
            }
        };
        let empty: Vec<LensArg> = Vec::new();
        let args: &[LensArg] = self
            .args_for
            .get(&name)
            .map_or(empty.as_slice(), Vec::as_slice);
        let (new_pattern, new_span) = self
            .registry
            .apply(&name, &self.pattern, args, &self.ctx)
            .map_err(|e| HandlerError::Rejected(format!("lens `{name}`: {e}")))?;
        self.pattern = new_pattern;
        self.span = new_span;
        Ok(ModelValue::Int(new_span))
    }
}

// ---------------------------------------------------------------------------
// DslBridgeHandler: wraps `Bridge::from_lens`.
// ---------------------------------------------------------------------------

/// Handler interpreting `EffectFamily::Bridge` effects against
/// `Bridge::from_lens`.
///
/// Accepts one kind:
///
/// - `compile`: with `args` as `ModelValue::Str(lens_name)`,
///   locates a `Stmt::LensDecl` with that name in the bound
///   program and runs `Bridge::from_lens`. The resulting `Bridge`
///   is pushed onto `self.compiled`; the effect returns
///   `ModelValue::Str("compiled:<name>")`.
pub struct DslBridgeHandler<'a> {
    /// The program containing the lens declarations.
    pub program: &'a Program,
    /// Successfully compiled bridges, in dispatch order.
    pub compiled: Vec<Bridge>,
}

impl<'a> DslBridgeHandler<'a> {
    /// Construct from a program.
    #[must_use]
    pub fn new(program: &'a Program) -> Self {
        Self {
            program,
            compiled: Vec::new(),
        }
    }
}

impl<'a> Handler for DslBridgeHandler<'a> {
    fn handle(&mut self, effect: &Effect) -> Result<ModelValue, HandlerError> {
        if effect.family != EffectFamily::Bridge {
            return Err(HandlerError::Rejected(format!(
                "DslBridgeHandler rejects {:?}",
                effect.family
            )));
        }
        if effect.kind != "compile" {
            return Err(HandlerError::Rejected(format!(
                "DslBridgeHandler unknown kind: {}",
                effect.kind
            )));
        }
        let name = match &effect.args {
            ModelValue::Str(s) => s.clone(),
            _ => {
                return Err(HandlerError::Rejected(
                    "bridge compile: expected Str args (lens name)".into(),
                ));
            }
        };
        let stmt = self
            .program
            .statements
            .iter()
            .find(|s| matches!(s, Stmt::LensDecl { name: n, .. } if n == &name))
            .ok_or_else(|| {
                HandlerError::Rejected(format!("lens decl `{name}` not found in program"))
            })?;
        let bridge = Bridge::from_lens_impl(stmt)
            .map_err(|e| HandlerError::Rejected(format!("Bridge::from_lens: {e}")))?;
        self.compiled.push(bridge);
        Ok(ModelValue::Str(format!("compiled:{name}")))
    }
}

/// Direct-stmt variant of [`DslBridgeHandler`]: holds an owned
/// statement rather than searching a program for a name, so the
/// public [`crate::bridge::Bridge::from_lens`] entry point can
/// drive it without needing a Program wrapper.
pub struct DslBridgeDirectHandler {
    /// The lens-declaration statement to compile.
    pub stmt: Stmt,
    /// Latest compiled bridge.
    pub last_bridge: Option<Bridge>,
    /// Latest BridgeError captured on failure.
    pub last_error: Option<BridgeError>,
}

impl DslBridgeDirectHandler {
    /// Construct from an owned statement.
    #[must_use]
    pub fn new(stmt: Stmt) -> Self {
        Self {
            stmt,
            last_bridge: None,
            last_error: None,
        }
    }
}

impl Handler for DslBridgeDirectHandler {
    fn handle(&mut self, effect: &Effect) -> Result<ModelValue, HandlerError> {
        if effect.family != EffectFamily::Bridge {
            return Err(HandlerError::Rejected(format!(
                "DslBridgeDirectHandler rejects {:?}",
                effect.family
            )));
        }
        if effect.kind != "compile_stmt" {
            return Err(HandlerError::Rejected(format!(
                "DslBridgeDirectHandler unknown kind: {}",
                effect.kind
            )));
        }
        match Bridge::from_lens_impl(&self.stmt) {
            Ok(bridge) => {
                self.last_bridge = Some(bridge);
                Ok(ModelValue::Str("compiled".into()))
            }
            Err(e) => {
                let msg = e.to_string();
                self.last_error = Some(e);
                Err(HandlerError::Rejected(msg))
            }
        }
    }
}

// ---------------------------------------------------------------------------
// DslKernelHandler: wraps `interpret_kernel`.
// ---------------------------------------------------------------------------

/// Handler interpreting `EffectFamily::Kernel` effects against
/// `kernel::interpret_kernel`.
///
/// Accepts one kind:
///
/// - `interpret`: with `args` as `ModelValue::Str(kind)`, locates a
///   `Stmt::ImprovDecl` with that kernel kind and runs
///   `interpret_kernel`. The resulting state map is stored at
///   `self.last_state`; the effect returns
///   `ModelValue::Str("interpreted:<kind>")`.
pub struct DslKernelHandler<'a> {
    /// The program containing the improv-kernel declarations.
    pub program: &'a Program,
    /// Last interpreted kernel state, keyed by state-variable name.
    pub last_state: Option<BTreeMap<String, KernelValue>>,
    /// Last KernelError captured when an internal dispatch failed.
    pub last_error: Option<KernelError>,
}

impl<'a> DslKernelHandler<'a> {
    /// Construct from a program.
    #[must_use]
    pub fn new(program: &'a Program) -> Self {
        Self {
            program,
            last_state: None,
            last_error: None,
        }
    }
}

impl<'a> Handler for DslKernelHandler<'a> {
    fn handle(&mut self, effect: &Effect) -> Result<ModelValue, HandlerError> {
        if effect.family != EffectFamily::Kernel {
            return Err(HandlerError::Rejected(format!(
                "DslKernelHandler rejects {:?}",
                effect.family
            )));
        }
        if effect.kind != "interpret" {
            return Err(HandlerError::Rejected(format!(
                "DslKernelHandler unknown kind: {}",
                effect.kind
            )));
        }
        let kind = match &effect.args {
            ModelValue::Str(s) => s.clone(),
            _ => {
                return Err(HandlerError::Rejected(
                    "kernel interpret: expected Str args (kernel kind)".into(),
                ));
            }
        };
        let mut found: Option<(&str, &[ImprovState], &[HandlerClause])> = None;
        for stmt in &self.program.statements {
            if let Stmt::ImprovDecl {
                kind: k,
                state,
                handler,
                ..
            } = stmt
            {
                if k == &kind {
                    found = Some((k.as_str(), state.as_slice(), handler.as_slice()));
                    break;
                }
            }
        }
        let (k, state, handler) = found.ok_or_else(|| {
            HandlerError::Rejected(format!("improv kernel `{kind}` not found in program"))
        })?;
        match interpret_kernel_impl(k, state, handler) {
            Ok(result) => {
                self.last_state = Some(result);
                Ok(ModelValue::Str(format!("interpreted:{kind}")))
            }
            Err(e) => {
                let msg = e.to_string();
                self.last_error = Some(e);
                Err(HandlerError::Rejected(msg))
            }
        }
    }
}

/// Direct-piece variant of [`DslKernelHandler`]: holds an owned
/// (kind, state, handler) tuple rather than a `Program` reference,
/// so the public [`crate::kernel::interpret_kernel`] entry point
/// can drive it without needing a Program wrapper.
pub struct DslKernelDirectHandler {
    /// Kernel kind tag (used in error messages).
    pub kind: String,
    /// State initialisers.
    pub state: Vec<ImprovState>,
    /// Handler clauses.
    pub handler: Vec<HandlerClause>,
    /// Latest interpreted state map.
    pub last_state: Option<BTreeMap<String, KernelValue>>,
    /// Latest KernelError captured on failure.
    pub last_error: Option<KernelError>,
}

impl DslKernelDirectHandler {
    /// Construct from owned kernel pieces.
    #[must_use]
    pub fn new(kind: String, state: Vec<ImprovState>, handler: Vec<HandlerClause>) -> Self {
        Self {
            kind,
            state,
            handler,
            last_state: None,
            last_error: None,
        }
    }
}

impl Handler for DslKernelDirectHandler {
    fn handle(&mut self, effect: &Effect) -> Result<ModelValue, HandlerError> {
        if effect.family != EffectFamily::Kernel {
            return Err(HandlerError::Rejected(format!(
                "DslKernelDirectHandler rejects {:?}",
                effect.family
            )));
        }
        if effect.kind != "interpret_direct" {
            return Err(HandlerError::Rejected(format!(
                "DslKernelDirectHandler unknown kind: {}",
                effect.kind
            )));
        }
        match interpret_kernel_impl(&self.kind, &self.state, &self.handler) {
            Ok(result) => {
                self.last_state = Some(result);
                Ok(ModelValue::Str(format!("interpreted:{}", self.kind)))
            }
            Err(e) => {
                let msg = e.to_string();
                self.last_error = Some(e);
                Err(HandlerError::Rejected(msg))
            }
        }
    }
}

// ---------------------------------------------------------------------------
// DslSchemaHandler: wraps `denote::denote` (the historical denote
// interpreter).
// ---------------------------------------------------------------------------

/// Handler interpreting `EffectFamily::Schema` effects against
/// `denote::denote`.
///
/// Accepts one kind:
///
/// - `denote_program`: runs `denote::denote` on the bound program.
///   The resulting `Schema` is stored at `self.last_schema`; the
///   effect returns `ModelValue::Str("ok")`.
pub struct DslSchemaHandler<'a> {
    /// Reference to the program being denoted.
    pub program: &'a Program,
    /// Latest Schema produced by a `denote_program` dispatch.
    pub last_schema: Option<Schema>,
    /// Latest DenoteError captured when an internal dispatch failed.
    pub last_error: Option<DenoteError>,
}

impl<'a> DslSchemaHandler<'a> {
    /// Construct from a program.
    #[must_use]
    pub fn new(program: &'a Program) -> Self {
        Self {
            program,
            last_schema: None,
            last_error: None,
        }
    }
}

impl<'a> Handler for DslSchemaHandler<'a> {
    fn handle(&mut self, effect: &Effect) -> Result<ModelValue, HandlerError> {
        if effect.family != EffectFamily::Schema {
            return Err(HandlerError::Rejected(format!(
                "DslSchemaHandler rejects {:?}",
                effect.family
            )));
        }
        if effect.kind != "denote_program" {
            return Err(HandlerError::Rejected(format!(
                "DslSchemaHandler unknown kind: {}",
                effect.kind
            )));
        }
        match denote_impl(self.program) {
            Ok(schema) => {
                self.last_schema = Some(schema);
                Ok(ModelValue::Str("ok".into()))
            }
            Err(e) => {
                let msg = e.to_string();
                self.last_error = Some(e);
                Err(HandlerError::Rejected(msg))
            }
        }
    }
}
