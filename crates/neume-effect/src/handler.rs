//! [`Handler`] trait and the `run` function that drives a [`crate::Term`]
//! through a handler.

use crate::effect::Effect;
use crate::term::Term;
use panproto_gat::ModelValue;
use thiserror::Error;

/// Errors raised during handler-driven evaluation.
#[derive(Debug, Error)]
pub enum HandlerError {
    /// The handler rejected an effect (wrong family, unknown kind, bad args).
    #[error("handler error: {0}")]
    Rejected(String),
}

/// A handler interprets effects, producing `ModelValue` results that get
/// fed back into the [`Term`]'s continuations.
///
/// Handlers are responsible for ONE (or several) effect families; an
/// effect from a family the handler doesn't support should be passed
/// upstream via [`HandlerError::Rejected`]. Handler composition (run
/// `handler_a` first, fall back to `handler_b` on rejection) is the
/// canonical pattern for combining handlers — see [`Chain`].
pub trait Handler: Send {
    /// Interpret the supplied effect.
    ///
    /// # Errors
    ///
    /// Returns [`HandlerError::Rejected`] if the handler doesn't support
    /// the effect.
    fn handle(&mut self, effect: &Effect) -> Result<ModelValue, HandlerError>;
}

/// Drive a `Term` to completion under a handler. Returns the final
/// `Pure(r)` value, or the first handler error encountered.
///
/// # Errors
///
/// Returns [`HandlerError::Rejected`] if any effect along the way is
/// rejected by the handler.
pub fn run<R: 'static + Send, H: Handler>(
    mut term: Term<R>,
    handler: &mut H,
) -> Result<R, HandlerError> {
    loop {
        match term {
            Term::Pure(r) => return Ok(r),
            Term::Impure {
                effect,
                continuation,
            } => {
                let result = handler.handle(&effect)?;
                term = continuation(result);
            }
        }
    }
}

/// Compose two handlers: try `first` first; if it rejects, try `second`.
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
            Err(HandlerError::Rejected(_)) => self.second.handle(effect),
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

/// A handler that rejects every effect. The identity element for
/// fall-through `Chain` composition: `Chain::new(h, NeverHandler) == h`
/// and `Chain::new(NeverHandler, h) == h` on observable trace.
#[derive(Debug, Default, Clone, Copy)]
pub struct NeverHandler;

impl Handler for NeverHandler {
    fn handle(&mut self, _effect: &Effect) -> Result<ModelValue, HandlerError> {
        Err(HandlerError::Rejected(
            "NeverHandler rejects every effect".to_owned(),
        ))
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
            Err(HandlerError::Rejected(format!(
                "FamilyHandler<{:?}> rejects family {:?}",
                self.family, effect.family
            )))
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
        let e2 = Effect::new(EffectFamily::Lens, "transpose", ModelValue::Int(5));
        let term: Term<i32> =
            Term::perform(e1.clone(), |_| 0).bind(move |_| Term::perform(e2.clone(), |_| 99));
        let mut h = TracingHandler::new();
        let r = run(term, &mut h).unwrap();
        assert_eq!(r, 99);
        assert_eq!(h.trace.len(), 2);
    }

    #[test]
    fn family_handler_rejects_off_family_effects() {
        let mut h = FamilyHandler::new(EffectFamily::Lens, TracingHandler::new());
        let off_family = Effect::new(EffectFamily::Sched, "advance", ModelValue::Null);
        let err = h.handle(&off_family).unwrap_err();
        matches!(err, HandlerError::Rejected(_));
    }

    #[test]
    fn chain_falls_through_on_rejection() {
        // First handler only accepts Lens; second is a global tracer.
        let lens_only = FamilyHandler::new(EffectFamily::Lens, TracingHandler::new());
        let global = TracingHandler::new();
        let mut chain = Chain::new(lens_only, global);

        let lens_eff = Effect::new(EffectFamily::Lens, "transpose", ModelValue::Null);
        let sched_eff = Effect::new(EffectFamily::Sched, "advance", ModelValue::Null);

        chain.handle(&lens_eff).unwrap();
        chain.handle(&sched_eff).unwrap();

        // lens_eff went to first (lens-only); sched_eff fell through to second.
        assert_eq!(chain.first.inner.trace.len(), 1);
        assert_eq!(chain.second.trace.len(), 1);
    }
}
