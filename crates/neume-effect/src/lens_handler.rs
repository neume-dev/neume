//! Production `LensHandler`: interprets `EffectFamily::Lens` effects.
//!
//! Accepts a single operation kind:
//!
//! - `apply(name: Str) -> Str`: record the lens name in the
//!   chronological application log; returns the string
//!   `"applied:<name>"` so the caller can confirm the lens fired.
//!
//! Rejects every other operation kind, and every effect from a
//! different family, so it composes cleanly with
//! [`crate::handler::Chain`].
//!
//! # Mathematical content
//!
//! The application log is a *free monoid* word: the sequence of
//! lens names is the chronological trace of `apply` calls, preserved
//! verbatim. Composition with `Chain` does not interleave the log
//! (each handler observes the effects that reach it), so the
//! observed order is exactly the order produced by the `Term`'s
//! `bind` chain.

use panproto_gat::ModelValue;

use crate::effect::{Effect, EffectFamily};
use crate::handler::{Handler, HandlerError};

/// Production implementation of the Lens-effect handler.
#[derive(Debug, Default)]
pub struct LensHandler {
    /// Chronological log of lens names dispatched, in `apply` order.
    pub applied: Vec<String>,
}

impl LensHandler {
    /// Construct a fresh handler with an empty application log.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl Handler for LensHandler {
    fn handle(&mut self, effect: &Effect) -> Result<ModelValue, HandlerError> {
        if effect.family != EffectFamily::Lens {
            return Err(HandlerError::Rejected(format!(
                "LensHandler rejects {:?}",
                effect.family
            )));
        }
        if effect.kind != "apply" {
            return Err(HandlerError::Rejected(format!(
                "LensHandler unknown kind: {}",
                effect.kind
            )));
        }
        let name = match &effect.args {
            ModelValue::Str(s) => s.clone(),
            _ => {
                return Err(HandlerError::Rejected("lens apply: expected Str".into()));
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
        let mut h = LensHandler::new();
        let r = h
            .handle(&Effect::new(
                EffectFamily::Lens,
                "apply",
                ModelValue::Str("transpose".into()),
            ))
            .unwrap();
        assert_eq!(r, ModelValue::Str("applied:transpose".into()));
    }

    #[test]
    fn apply_log_records_chronological_order() {
        let mut h = LensHandler::new();
        for name in ["humanize", "swing", "transpose", "humanize"] {
            h.handle(&Effect::new(
                EffectFamily::Lens,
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
    fn unknown_kind_is_rejected() {
        let mut h = LensHandler::new();
        let err = h
            .handle(&Effect::new(
                EffectFamily::Lens,
                "no_such_op",
                ModelValue::Null,
            ))
            .unwrap_err();
        assert!(matches!(err, HandlerError::Rejected(_)));
    }

    #[test]
    fn wrong_family_is_rejected() {
        let mut h = LensHandler::new();
        let err = h
            .handle(&Effect::new(
                EffectFamily::Sched,
                "advance",
                ModelValue::Int(1),
            ))
            .unwrap_err();
        assert!(matches!(err, HandlerError::Rejected(_)));
    }

    #[test]
    fn non_str_args_are_rejected() {
        let mut h = LensHandler::new();
        let err = h
            .handle(&Effect::new(
                EffectFamily::Lens,
                "apply",
                ModelValue::Int(1),
            ))
            .unwrap_err();
        assert!(matches!(err, HandlerError::Rejected(_)));
    }
}
