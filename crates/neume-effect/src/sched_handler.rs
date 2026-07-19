//! Production `SchedHandler`: interprets `EffectFamily::Sched` effects.
//!
//! Accepts two operation kinds:
//!
//! - `advance(n: Int) -> Int`: advance the internal tick cursor by
//!   `n` ticks and return the new cursor value.
//! - `emit(value)`: record `value` as an event observed at the
//!   current cursor; returns `Null`.
//!
//! Rejects every other operation kind, and every effect from a
//! different family, so it composes cleanly with
//! [`crate::handler::Chain`].
//!
//! # Mathematical content
//!
//! After any well-typed sequence of `advance` calls with
//! non-negative `n`, the tick counter is non-decreasing — the
//! standard monotonicity invariant of a forward-only scheduler.
//! Furthermore, advance composes additively:
//!
//! `tick_after(advance(a); advance(b)) == tick_after(advance(a + b))`
//!
//! a property the `Sched` family inherits from `(Z, +, 0)` as a
//! monoid acting on the cursor.

use panproto_gat::ModelValue;

use crate::effect::{Effect, EffectFamily};
use crate::handler::{Handler, HandlerError};

/// Production implementation of the Schedule-effect handler.
#[derive(Debug, Default)]
pub struct SchedHandler {
    /// Current tick cursor. Monotone non-decreasing under
    /// non-negative advances; reset only by direct field access
    /// or by construction.
    pub tick: i64,
    /// Chronological log of `emit` arguments, in the order they
    /// were observed. The handler does not interpret the payload
    /// (it stores `ModelValue` verbatim); downstream code is
    /// responsible for shape-checking the events.
    pub emitted: Vec<(i64, ModelValue)>,
}

impl SchedHandler {
    /// Construct a fresh scheduler with cursor 0 and empty emit log.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl Handler for SchedHandler {
    fn handle(&mut self, effect: &Effect) -> Result<ModelValue, HandlerError> {
        if effect.family != EffectFamily::Sched {
            return Err(HandlerError::Rejected(format!(
                "SchedHandler rejects {:?}",
                effect.family
            )));
        }
        match effect.kind.as_str() {
            "advance" => {
                let n = match effect.args {
                    ModelValue::Int(n) => n,
                    _ => {
                        return Err(HandlerError::Rejected("advance: expected Int".into()));
                    }
                };
                self.tick = self.tick.saturating_add(n);
                Ok(ModelValue::Int(self.tick))
            }
            "emit" => {
                self.emitted.push((self.tick, effect.args.clone()));
                Ok(ModelValue::Null)
            }
            other => Err(HandlerError::Rejected(format!(
                "SchedHandler unknown kind: {other}"
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advance_returns_new_cursor() {
        let mut h = SchedHandler::new();
        let r = h
            .handle(&Effect::new(
                EffectFamily::Sched,
                "advance",
                ModelValue::Int(7),
            ))
            .unwrap();
        assert_eq!(r, ModelValue::Int(7));
        assert_eq!(h.tick, 7);
    }

    #[test]
    fn advances_compose_additively() {
        // tick_after(advance(a); advance(b)) == tick_after(advance(a+b))
        for (a, b) in [(0, 0), (3, 5), (10, 100), (1, 1)] {
            let mut split = SchedHandler::new();
            split
                .handle(&Effect::new(
                    EffectFamily::Sched,
                    "advance",
                    ModelValue::Int(a),
                ))
                .unwrap();
            split
                .handle(&Effect::new(
                    EffectFamily::Sched,
                    "advance",
                    ModelValue::Int(b),
                ))
                .unwrap();

            let mut combined = SchedHandler::new();
            combined
                .handle(&Effect::new(
                    EffectFamily::Sched,
                    "advance",
                    ModelValue::Int(a + b),
                ))
                .unwrap();
            assert_eq!(
                split.tick, combined.tick,
                "advance({a}); advance({b}) must equal advance({}+{}) on tick",
                a, b
            );
        }
    }

    #[test]
    fn cursor_is_monotone_under_nonnegative_advances() {
        let mut h = SchedHandler::new();
        let mut prev = 0i64;
        for n in [0i64, 1, 2, 5, 10, 0, 100] {
            h.handle(&Effect::new(
                EffectFamily::Sched,
                "advance",
                ModelValue::Int(n),
            ))
            .unwrap();
            assert!(
                h.tick >= prev,
                "tick must be monotone non-decreasing under advance({n})"
            );
            prev = h.tick;
        }
    }

    #[test]
    fn emit_records_event_at_current_cursor() {
        let mut h = SchedHandler::new();
        h.handle(&Effect::new(
            EffectFamily::Sched,
            "advance",
            ModelValue::Int(48),
        ))
        .unwrap();
        h.handle(&Effect::new(
            EffectFamily::Sched,
            "emit",
            ModelValue::Int(60),
        ))
        .unwrap();
        h.handle(&Effect::new(
            EffectFamily::Sched,
            "advance",
            ModelValue::Int(48),
        ))
        .unwrap();
        h.handle(&Effect::new(
            EffectFamily::Sched,
            "emit",
            ModelValue::Int(62),
        ))
        .unwrap();
        assert_eq!(h.emitted.len(), 2);
        assert_eq!(h.emitted[0], (48, ModelValue::Int(60)));
        assert_eq!(h.emitted[1], (96, ModelValue::Int(62)));
    }

    #[test]
    fn unknown_kind_is_rejected() {
        let mut h = SchedHandler::new();
        let err = h
            .handle(&Effect::new(
                EffectFamily::Sched,
                "no_such_op",
                ModelValue::Null,
            ))
            .unwrap_err();
        assert!(matches!(err, HandlerError::Rejected(_)));
    }

    #[test]
    fn wrong_family_is_rejected() {
        let mut h = SchedHandler::new();
        let err = h
            .handle(&Effect::new(
                EffectFamily::Lens,
                "transpose",
                ModelValue::Null,
            ))
            .unwrap_err();
        assert!(matches!(err, HandlerError::Rejected(_)));
    }

    #[test]
    fn non_int_advance_is_rejected() {
        let mut h = SchedHandler::new();
        let err = h
            .handle(&Effect::new(
                EffectFamily::Sched,
                "advance",
                ModelValue::Str("not-int".into()),
            ))
            .unwrap_err();
        assert!(matches!(err, HandlerError::Rejected(_)));
    }
}
