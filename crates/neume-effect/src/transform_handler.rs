//! Production `TransformHandler`: interprets `EffectFamily::Transform` effects.
//!
//! Accepts a single operation kind:
//!
//! - `apply(name: Str) -> Str`: record the transform name in the
//!   chronological application log; returns the string
//!   `"applied:<name>"` so the caller can confirm the transform fired.
//!
//! Leaves every other operation kind and every effect from a
//! different family unhandled, so it composes cleanly with
//! [`crate::handler::Chain`].
//!
//! # Mathematical content
//!
//! The application log is a *free monoid* word: the sequence of
//! transform names is the chronological trace of `apply` calls, preserved
//! verbatim. Composition with `Chain` does not interleave the log
//! (each handler observes the effects that reach it), so the
//! observed order is exactly the order produced by the `Term`'s
//! `bind` chain.

use panproto_gat::ModelValue;

use crate::effect::{Effect, EffectFamily};
use crate::handler::{Handler, HandlerError};

/// Production implementation of the transform-effect handler.
#[derive(Debug, Default)]
pub struct TransformHandler {
    /// Chronological log of transform names dispatched, in `apply` order.
    pub applied: Vec<String>,
}

impl TransformHandler {
    /// Construct a fresh handler with an empty application log.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl Handler for TransformHandler {
    fn handle(&mut self, effect: &Effect) -> Result<ModelValue, HandlerError> {
        if effect.family != EffectFamily::Transform {
            return Err(HandlerError::unhandled(effect));
        }
        if effect.kind != "apply" {
            return Err(HandlerError::unhandled(effect));
        }
        let name = match &effect.args {
            ModelValue::Str(s) => s.clone(),
            _ => {
                return Err(HandlerError::failed(effect, "expected Str argument"));
            }
        };
        self.applied.push(name.clone());
        Ok(ModelValue::Str(format!("applied:{name}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_returns_applied_marker() {
        let mut h = TransformHandler::new();
        let r = h
            .handle(&Effect::new(
                EffectFamily::Transform,
                "apply",
                ModelValue::Str("transpose".into()),
            ))
            .unwrap();
        assert_eq!(r, ModelValue::Str("applied:transpose".into()));
    }

    #[test]
    fn apply_log_records_chronological_order() {
        let mut h = TransformHandler::new();
        for name in ["humanize", "swing", "transpose", "humanize"] {
            h.handle(&Effect::new(
                EffectFamily::Transform,
                "apply",
                ModelValue::Str(name.into()),
            ))
            .unwrap();
        }
        assert_eq!(
            h.applied,
            vec!["humanize", "swing", "transpose", "humanize"]
        );
    }

    #[test]
    fn unknown_kind_is_unhandled() {
        let mut h = TransformHandler::new();
        let err = h
            .handle(&Effect::new(
                EffectFamily::Transform,
                "no_such_op",
                ModelValue::Null,
            ))
            .unwrap_err();
        assert!(matches!(err, HandlerError::Unhandled { .. }));
    }

    #[test]
    fn wrong_family_is_unhandled() {
        let mut h = TransformHandler::new();
        let err = h
            .handle(&Effect::new(
                EffectFamily::Sched,
                "advance",
                ModelValue::Int(1),
            ))
            .unwrap_err();
        assert!(matches!(err, HandlerError::Unhandled { .. }));
    }

    #[test]
    fn non_str_args_fail() {
        let mut h = TransformHandler::new();
        let err = h
            .handle(&Effect::new(
                EffectFamily::Transform,
                "apply",
                ModelValue::Int(1),
            ))
            .unwrap_err();
        assert!(matches!(err, HandlerError::Failed { .. }));
    }
}
