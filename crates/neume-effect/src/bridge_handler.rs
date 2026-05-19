//! Production `BridgeHandler`: interprets `EffectFamily::Bridge` effects.
//!
//! Accepts a single operation kind:
//!
//! - `apply(name: Str) -> Str`: record the recipe-bridge name in
//!   the chronological dispatch log; returns the string
//!   `"bridged:<name>"` so the caller can confirm the bridge fired.
//!
//! Rejects every other operation kind, and every effect from a
//! different family, so it composes cleanly with
//! [`crate::handler::Chain`].
//!
//! # Mathematical content
//!
//! The dispatch log is a *free monoid* word on bridge names, formed
//! by the sequence of `apply` calls observed. Like `LensHandler`,
//! the log preserves chronological order without interleaving across
//! `Chain` boundaries; each handler in a chain sees only the effects
//! that reach it via fall-through, and within a single handler the
//! observed order matches the `Term`'s `bind` chain.

use panproto_gat::ModelValue;

use crate::effect::{Effect, EffectFamily};
use crate::handler::{Handler, HandlerError};

/// Production implementation of the Bridge-effect handler.
#[derive(Debug, Default)]
pub struct BridgeHandler {
    /// Chronological log of bridge names dispatched, in `apply` order.
    pub applied: Vec<String>,
}

impl BridgeHandler {
    /// Construct a fresh handler with an empty dispatch log.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl Handler for BridgeHandler {
    fn handle(&mut self, effect: &Effect) -> Result<ModelValue, HandlerError> {
        if effect.family != EffectFamily::Bridge {
            return Err(HandlerError::Rejected(format!(
                "BridgeHandler rejects {:?}",
                effect.family
            )));
        }
        if effect.kind != "apply" {
            return Err(HandlerError::Rejected(format!(
                "BridgeHandler unknown kind: {}",
                effect.kind
            )));
        }
        let name = match &effect.args {
            ModelValue::Str(s) => s.clone(),
            _ => {
                return Err(HandlerError::Rejected(
                    "bridge apply: expected Str".into(),
                ));
            }
        };
        self.applied.push(name.clone());
        Ok(ModelValue::Str(format!("bridged:{name}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_returns_bridged_marker() {
        let mut h = BridgeHandler::new();
        let r = h
            .handle(&Effect::new(
                EffectFamily::Bridge,
                "apply",
                ModelValue::Str("western_to_carnatic".into()),
            ))
            .unwrap();
        assert_eq!(
            r,
            ModelValue::Str("bridged:western_to_carnatic".into())
        );
    }

    #[test]
    fn apply_log_records_chronological_order() {
        let mut h = BridgeHandler::new();
        for name in ["a_to_b", "b_to_c", "a_to_b"] {
            h.handle(&Effect::new(
                EffectFamily::Bridge,
                "apply",
                ModelValue::Str(name.into()),
            ))
            .unwrap();
        }
        assert_eq!(h.applied, vec!["a_to_b", "b_to_c", "a_to_b"]);
    }

    #[test]
    fn unknown_kind_is_rejected() {
        let mut h = BridgeHandler::new();
        let err = h
            .handle(&Effect::new(
                EffectFamily::Bridge,
                "no_such_op",
                ModelValue::Null,
            ))
            .unwrap_err();
        assert!(matches!(err, HandlerError::Rejected(_)));
    }

    #[test]
    fn wrong_family_is_rejected() {
        let mut h = BridgeHandler::new();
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
        let mut h = BridgeHandler::new();
        let err = h
            .handle(&Effect::new(
                EffectFamily::Bridge,
                "apply",
                ModelValue::Int(1),
            ))
            .unwrap_err();
        assert!(matches!(err, HandlerError::Rejected(_)));
    }
}
