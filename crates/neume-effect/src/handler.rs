//! [`Handler`] trait and the `run` function that drives a [`crate::Term`]
//! through a handler.

use crate::effect::Effect;
use crate::term::Term;
use neume_stoch::{SeedLabel, SeedPath};
use panproto_gat::ModelValue;
use rand::RngExt;
use thiserror::Error;

/// Errors raised during handler-driven evaluation.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum HandlerError {
    /// This handler does not interpret the effect's family or kind.
    ///
    /// A [`Chain`] responds by trying its next handler.
    #[error("unhandled effect {family:?}/{kind}")]
    Unhandled {
        /// Effect family that was not handled.
        family: crate::effect::EffectFamily,
        /// Effect kind that was not handled.
        kind: String,
    },
    /// A handler recognized the effect but could not interpret it.
    ///
    /// A [`Chain`] propagates this error immediately.
    #[error("effect {family:?}/{kind} failed: {reason}")]
    Failed {
        /// Effect family whose interpretation failed.
        family: crate::effect::EffectFamily,
        /// Effect kind whose interpretation failed.
        kind: String,
        /// Human-readable failure detail.
        reason: String,
    },
}

/// One observed effect request and the handler response it produced.
#[derive(Clone, Debug, PartialEq)]
pub struct EffectTraceEntry {
    /// Effect presented to the handler stack.
    pub effect: Effect,
    /// Successful result or terminal handler error.
    pub response: Result<ModelValue, HandlerError>,
}

/// Finite observable behavior of one term evaluation.
///
/// Continuations cannot be compared directly. This value supplies the
/// reusable extensional boundary used by law tests and higher-level handler
/// wiring: the ordered effect/response trace plus the final result.
#[derive(Debug, PartialEq)]
pub struct TermObservation<R> {
    /// Ordered requests and responses, including a terminal error response.
    pub trace: Vec<EffectTraceEntry>,
    /// Pure result or terminal handler error.
    pub result: Result<R, HandlerError>,
}

/// One deterministic response in a [`ScriptedHandler`].
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptedResponse {
    effect: Effect,
    response: Result<ModelValue, HandlerError>,
}

impl ScriptedResponse {
    /// Script a successful response for `effect`.
    #[must_use]
    pub const fn success(effect: Effect, result: ModelValue) -> Self {
        Self {
            effect,
            response: Ok(result),
        }
    }

    /// Script an explicit unhandled response for `effect`.
    #[must_use]
    pub fn unhandled(effect: Effect) -> Self {
        let error = HandlerError::unhandled(&effect);
        Self {
            effect,
            response: Err(error),
        }
    }

    /// Script an interpretation failure for `effect`.
    #[must_use]
    pub fn failed(effect: Effect, reason: impl Into<String>) -> Self {
        let error = HandlerError::failed(&effect, reason);
        Self {
            effect,
            response: Err(error),
        }
    }

    /// Effect this response expects.
    #[must_use]
    pub const fn effect(&self) -> &Effect {
        &self.effect
    }

    /// Borrow the scripted response.
    pub const fn response(&self) -> &Result<ModelValue, HandlerError> {
        &self.response
    }
}

/// Deterministic finite handler used for observation, testing, and replayable
/// upper-layer evaluation.
///
/// The next scripted entry is consumed only when its effect exactly matches
/// the request. A mismatch or exhausted script returns
/// [`HandlerError::Unhandled`] without advancing, allowing this handler to
/// participate in a left-biased [`Chain`]. A matching entry may return
/// success, unhandled, or failure exactly as scripted.
#[derive(Clone, Debug)]
pub struct ScriptedHandler {
    script: Vec<ScriptedResponse>,
    position: usize,
}

impl ScriptedHandler {
    /// Construct a handler at the beginning of `script`.
    #[must_use]
    pub const fn new(script: Vec<ScriptedResponse>) -> Self {
        Self {
            script,
            position: 0,
        }
    }

    /// Number of entries consumed.
    #[must_use]
    pub const fn position(&self) -> usize {
        self.position
    }

    /// Number of entries not yet consumed.
    #[must_use]
    pub fn remaining(&self) -> usize {
        self.script.len().saturating_sub(self.position)
    }

    /// Whether every scripted entry was consumed.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.remaining() == 0
    }
}

impl Handler for ScriptedHandler {
    fn handle(&mut self, effect: &Effect) -> Result<ModelValue, HandlerError> {
        let Some(entry) = self.script.get(self.position) else {
            return Err(HandlerError::unhandled(effect));
        };
        if entry.effect != *effect {
            return Err(HandlerError::unhandled(effect));
        }
        self.position += 1;
        entry.response.clone()
    }
}

impl HandlerError {
    /// Construct an error indicating that a handler does not own this
    /// effect's family or kind.
    #[must_use]
    pub fn unhandled(effect: &Effect) -> Self {
        Self::Unhandled {
            family: effect.family,
            kind: effect.kind.clone(),
        }
    }

    /// Construct an error indicating that interpretation of a recognized
    /// effect failed.
    #[must_use]
    pub fn failed(effect: &Effect, reason: impl Into<String>) -> Self {
        Self::Failed {
            family: effect.family,
            kind: effect.kind.clone(),
            reason: reason.into(),
        }
    }
}

/// A handler interprets effects, producing `ModelValue` results that get
/// fed back into the [`Term`]'s continuations.
///
/// Handlers are responsible for ONE (or several) effect families; an
/// effect from a family or kind the handler doesn't support should be passed
/// upstream via [`HandlerError::Unhandled`]. Handler composition (run
/// `handler_a` first, fall back to `handler_b` when unhandled) is the
/// canonical pattern for combining handlers: see [`Chain`].
pub trait Handler: Send {
    /// Interpret the supplied effect.
    ///
    /// # Errors
    ///
    /// Returns [`HandlerError::Unhandled`] if the handler doesn't support
    /// the effect, or [`HandlerError::Failed`] if it recognizes the effect
    /// but cannot interpret it.
    fn handle(&mut self, effect: &Effect) -> Result<ModelValue, HandlerError>;
}

/// Drive a `Term` to completion under a handler. Returns the final
/// `Pure(r)` value, or the first handler error encountered.
///
/// # Errors
///
/// Returns the first [`HandlerError`] produced while interpreting an effect.
pub fn run<R: 'static + Send, H: Handler>(
    term: Term<R>,
    handler: &mut H,
) -> Result<R, HandlerError> {
    run_with_observer(term, handler, |_, _| {})
}

/// Drive a term while observing every handler response.
///
/// The observer runs once for each effect, including the effect whose
/// response terminates evaluation with an error. It may inspect but cannot
/// change the response.
///
/// # Errors
///
/// Returns the first handler error after presenting it to `observer`.
pub fn run_with_observer<R, H, O>(
    mut term: Term<R>,
    handler: &mut H,
    mut observer: O,
) -> Result<R, HandlerError>
where
    R: 'static + Send,
    H: Handler,
    O: FnMut(&Effect, &Result<ModelValue, HandlerError>),
{
    loop {
        match term {
            Term::Pure(r) => return Ok(r),
            Term::Impure {
                effect,
                continuation,
            } => {
                let response = handler.handle(&effect);
                observer(&effect, &response);
                term = continuation(response?);
            }
        }
    }
}

/// Evaluate a term into its finite observable trace and final result.
#[must_use]
pub fn observe<R: 'static + Send, H: Handler>(
    term: Term<R>,
    handler: &mut H,
) -> TermObservation<R> {
    let mut trace = Vec::new();
    let result = run_with_observer(term, handler, |effect, response| {
        trace.push(EffectTraceEntry {
            effect: effect.clone(),
            response: response.clone(),
        });
    });
    TermObservation { trace, result }
}

/// Compose two handlers: try `first` first; if the effect is unhandled,
/// try `second`. Interpretation failures propagate immediately.
pub struct Chain<A: Handler, B: Handler> {
    /// First handler tried.
    pub first: A,
    /// Fallback handler.
    pub second: B,
}

impl<A: Handler, B: Handler> Chain<A, B> {
    /// Construct a chain.
    pub fn new(first: A, second: B) -> Self {
        Self { first, second }
    }
}

impl<A: Handler, B: Handler> Handler for Chain<A, B> {
    fn handle(&mut self, effect: &Effect) -> Result<ModelValue, HandlerError> {
        match self.first.handle(effect) {
            Ok(v) => Ok(v),
            Err(HandlerError::Unhandled { .. }) => self.second.handle(effect),
            Err(error @ HandlerError::Failed { .. }) => Err(error),
        }
    }
}

/// A tracing handler that records every effect it sees in a `Vec`. Always
/// returns `Null` as the effect result; useful as a fixture for testing
/// the `run` loop and as a witness for [`Handler`] composition tests.
#[derive(Debug, Default)]
pub struct TracingHandler {
    /// Trace of all effects observed, in order.
    pub trace: Vec<Effect>,
}

impl TracingHandler {
    /// Construct an empty tracer.
    #[must_use]
    pub fn new() -> Self {
        Self { trace: Vec::new() }
    }
}

impl Handler for TracingHandler {
    fn handle(&mut self, effect: &Effect) -> Result<ModelValue, HandlerError> {
        self.trace.push(effect.clone());
        Ok(ModelValue::Null)
    }
}

/// Reproducible handler for `Rand/draw` effects.
///
/// Each handled draw uses the next indexed child of the supplied
/// [`SeedPath`], so extending a computation never changes its existing draw
/// prefix.
#[derive(Clone, Debug)]
pub struct RandHandler {
    path: SeedPath,
    draw_index: u64,
}

impl RandHandler {
    /// Construct a handler at the first draw of `path`.
    #[must_use]
    pub const fn new(path: SeedPath) -> Self {
        Self {
            path,
            draw_index: 0,
        }
    }

    /// Number of draws already interpreted.
    #[must_use]
    pub const fn draw_index(&self) -> u64 {
        self.draw_index
    }
}

impl Handler for RandHandler {
    fn handle(&mut self, effect: &Effect) -> Result<ModelValue, HandlerError> {
        if effect.family != crate::effect::EffectFamily::Rand || effect.kind != "draw" {
            return Err(HandlerError::unhandled(effect));
        }
        let next_index = self
            .draw_index
            .checked_add(1)
            .ok_or_else(|| HandlerError::failed(effect, "draw index overflow"))?;
        let mut rng = self.path.child(SeedLabel::Index(self.draw_index)).rng();
        let result = match &effect.args {
            ModelValue::Null => ModelValue::Int(rng.random::<i64>() & i64::MAX),
            ModelValue::Int(upper) if *upper > 0 => ModelValue::Int(rng.random_range(0..*upper)),
            ModelValue::Int(_) => {
                return Err(HandlerError::failed(
                    effect,
                    "draw upper bound must be positive",
                ));
            }
            _ => {
                return Err(HandlerError::failed(
                    effect,
                    "draw expects Null or a positive Int upper bound",
                ));
            }
        };
        self.draw_index = next_index;
        Ok(result)
    }
}

/// Handler middleware that records both effects and delegated results.
pub struct RecordingHandler<H: Handler> {
    /// Editable performance trace in interpretation order.
    pub trace: Vec<(Effect, ModelValue)>,
    /// Handler that performs the actual effects.
    pub inner: H,
}

impl<H: Handler> RecordingHandler<H> {
    /// Wrap `inner` with an initially empty trace.
    #[must_use]
    pub fn new(inner: H) -> Self {
        Self {
            trace: Vec::new(),
            inner,
        }
    }

    /// Consume the middleware and return its handler and trace.
    #[must_use]
    pub fn into_parts(self) -> (H, Vec<(Effect, ModelValue)>) {
        (self.inner, self.trace)
    }
}

impl<H: Handler> Handler for RecordingHandler<H> {
    fn handle(&mut self, effect: &Effect) -> Result<ModelValue, HandlerError> {
        let result = self.inner.handle(effect)?;
        self.trace.push((effect.clone(), result.clone()));
        Ok(result)
    }
}

/// Handler that replays a previously recorded effect/result trace.
#[derive(Clone, Debug)]
pub struct ReplayHandler {
    trace: Vec<(Effect, ModelValue)>,
    position: usize,
}

impl ReplayHandler {
    /// Construct a replay handler from an editable recorded trace.
    #[must_use]
    pub const fn new(trace: Vec<(Effect, ModelValue)>) -> Self {
        Self { trace, position: 0 }
    }

    /// Number of entries not yet replayed.
    #[must_use]
    pub fn remaining(&self) -> usize {
        self.trace.len().saturating_sub(self.position)
    }
}

impl Handler for ReplayHandler {
    fn handle(&mut self, effect: &Effect) -> Result<ModelValue, HandlerError> {
        let Some((recorded_effect, result)) = self.trace.get(self.position) else {
            return Err(HandlerError::failed(effect, "replay trace exhausted"));
        };
        if recorded_effect != effect {
            return Err(HandlerError::failed(
                effect,
                format!(
                    "replay effect mismatch at entry {}: recorded {recorded_effect:?}",
                    self.position
                ),
            ));
        }
        self.position += 1;
        Ok(result.clone())
    }
}

/// A handler that rejects every effect. The identity element for
/// fall-through `Chain` composition: `Chain::new(h, NeverHandler) == h`
/// and `Chain::new(NeverHandler, h) == h` on observable trace.
#[derive(Debug, Default, Clone, Copy)]
pub struct NeverHandler;

impl Handler for NeverHandler {
    fn handle(&mut self, effect: &Effect) -> Result<ModelValue, HandlerError> {
        Err(HandlerError::unhandled(effect))
    }
}

/// A family-filter handler that only accepts effects from a specific family
/// and rejects all others; useful for composing per-family handlers via
/// [`Chain`].
pub struct FamilyHandler<H: Handler> {
    /// The family this handler accepts.
    pub family: crate::effect::EffectFamily,
    /// Inner handler that processes accepted effects.
    pub inner: H,
}

impl<H: Handler> FamilyHandler<H> {
    /// Construct a family handler.
    pub fn new(family: crate::effect::EffectFamily, inner: H) -> Self {
        Self { family, inner }
    }
}

impl<H: Handler> Handler for FamilyHandler<H> {
    fn handle(&mut self, effect: &Effect) -> Result<ModelValue, HandlerError> {
        if effect.family == self.family {
            self.inner.handle(effect)
        } else {
            Err(HandlerError::unhandled(effect))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::EffectFamily;

    #[test]
    fn run_extracts_pure_value_immediately() {
        let term: Term<i32> = Term::pure_value(42);
        let mut h = TracingHandler::new();
        let r = run(term, &mut h).unwrap();
        assert_eq!(r, 42);
        assert!(h.trace.is_empty());
    }

    #[test]
    fn run_drives_one_impure_step() {
        let eff = Effect::new(EffectFamily::Sched, "advance", ModelValue::Int(10));
        let term: Term<i32> = Term::perform(eff.clone(), |_| 7);
        let mut h = TracingHandler::new();
        let r = run(term, &mut h).unwrap();
        assert_eq!(r, 7);
        assert_eq!(h.trace, vec![eff]);
    }

    #[test]
    fn run_drives_chained_impure_steps() {
        let e1 = Effect::new(EffectFamily::Sched, "advance", ModelValue::Int(1));
        let e2 = Effect::new(EffectFamily::Transform, "transpose", ModelValue::Int(5));
        let term: Term<i32> =
            Term::perform(e1.clone(), |_| 0).bind(move |_| Term::perform(e2.clone(), |_| 99));
        let mut h = TracingHandler::new();
        let r = run(term, &mut h).unwrap();
        assert_eq!(r, 99);
        assert_eq!(h.trace.len(), 2);
    }

    #[test]
    fn family_handler_leaves_off_family_effects_unhandled() {
        let mut h = FamilyHandler::new(EffectFamily::Transform, TracingHandler::new());
        let off_family = Effect::new(EffectFamily::Sched, "advance", ModelValue::Null);
        let err = h.handle(&off_family).unwrap_err();
        assert!(matches!(err, HandlerError::Unhandled { .. }));
    }

    #[test]
    fn chain_falls_through_when_unhandled() {
        // First handler only accepts Transform; second is a global tracer.
        let transform_only = FamilyHandler::new(EffectFamily::Transform, TracingHandler::new());
        let global = TracingHandler::new();
        let mut chain = Chain::new(transform_only, global);

        let transform_eff = Effect::new(EffectFamily::Transform, "transpose", ModelValue::Null);
        let sched_eff = Effect::new(EffectFamily::Sched, "advance", ModelValue::Null);

        chain.handle(&transform_eff).unwrap();
        chain.handle(&sched_eff).unwrap();

        // transform_eff went to first (transform-only); sched_eff fell through to second.
        assert_eq!(chain.first.inner.trace.len(), 1);
        assert_eq!(chain.second.trace.len(), 1);
    }

    #[test]
    fn chain_propagates_in_family_failure() {
        struct FailingHandler;

        impl Handler for FailingHandler {
            fn handle(&mut self, effect: &Effect) -> Result<ModelValue, HandlerError> {
                Err(HandlerError::failed(effect, "malformed payload"))
            }
        }

        let fallback = TracingHandler::new();
        let mut chain = Chain::new(FailingHandler, fallback);
        let effect = Effect::new(
            EffectFamily::Sched,
            "advance",
            ModelValue::Str("bad".into()),
        );
        let error = chain.handle(&effect).unwrap_err();

        assert!(matches!(
            error,
            HandlerError::Failed {
                family: EffectFamily::Sched,
                ref kind,
                ref reason,
            } if kind == "advance" && reason == "malformed payload"
        ));
        assert!(chain.second.trace.is_empty());
    }

    #[test]
    fn rand_recording_replays_identical_draw_sequence() {
        let effects = [
            Effect::rand_draw(ModelValue::Int(12)),
            Effect::rand_draw(ModelValue::Null),
            Effect::rand_draw(ModelValue::Int(7)),
        ];
        let mut recording = RecordingHandler::new(RandHandler::new(SeedPath::root(42)));
        let original: Vec<ModelValue> = effects
            .iter()
            .map(|effect| recording.handle(effect).unwrap())
            .collect();
        assert_eq!(recording.trace.len(), effects.len());

        let mut replay = ReplayHandler::new(recording.trace.clone());
        let reproduced: Vec<ModelValue> = effects
            .iter()
            .map(|effect| replay.handle(effect).unwrap())
            .collect();
        assert_eq!(reproduced, original);
        assert_eq!(replay.remaining(), 0);
    }

    #[test]
    fn rand_handler_is_deterministic_and_rejects_other_effects() {
        let draw = Effect::rand_draw(ModelValue::Int(16));
        let mut first = RandHandler::new(SeedPath::root(9));
        let mut second = RandHandler::new(SeedPath::root(9));
        for _ in 0..8 {
            assert_eq!(first.handle(&draw).unwrap(), second.handle(&draw).unwrap());
        }
        let other = Effect::new(EffectFamily::Sched, "advance", ModelValue::Int(1));
        assert!(matches!(
            first.handle(&other),
            Err(HandlerError::Unhandled { .. })
        ));
    }
}
