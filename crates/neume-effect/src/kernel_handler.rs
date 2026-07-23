//! Production `KernelHandler`: interprets `EffectFamily::Kernel` effects.
//!
//! Models a deterministic generative-kernel state machine driven by
//! a ChaCha8 PRNG. Accepts:
//!
//! - `seed(n: Int) -> Int`: reset the PRNG with the supplied seed
//!   (treated as a `u64` via two's-complement reinterpretation);
//!   returns the seed.
//! - `next() -> Int`: produce the next deterministic 63-bit
//!   value from the PRNG and update the internal state.
//!
//! Leaves every other operation kind and every effect from a
//! different family unhandled, so it composes cleanly with
//! [`crate::handler::Chain`].
//!
//! # Mathematical content
//!
//! `KernelHandler` is a deterministic Mealy machine: state is a
//! ChaCha8 PRNG instance; the transition function for `next` is
//! `state -> (state', output)` where `state'` is the PRNG advanced
//! by one block and `output` is the resulting 63-bit integer.
//! Re-seeding with the same value produces the same `next()`
//! sequence — the seed-reproducibility law witnessed in the
//! per-module tests.

use panproto_gat::ModelValue;
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::effect::{Effect, EffectFamily};
use crate::handler::{Handler, HandlerError};

/// Production implementation of the Kernel-effect handler.
pub struct KernelHandler {
    rng: ChaCha8Rng,
    /// The seed value used for the current PRNG state. Updated by
    /// every `seed` effect.
    pub seed: u64,
}

impl Default for KernelHandler {
    fn default() -> Self {
        Self::with_seed(0)
    }
}

impl std::fmt::Debug for KernelHandler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KernelHandler")
            .field("seed", &self.seed)
            .finish()
    }
}

impl KernelHandler {
    /// Construct a kernel with the given seed.
    #[must_use]
    pub fn with_seed(seed: u64) -> Self {
        Self {
            rng: ChaCha8Rng::seed_from_u64(seed),
            seed,
        }
    }

    /// Construct a fresh kernel with seed 0.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn reseed(&mut self, seed: u64) {
        self.seed = seed;
        self.rng = ChaCha8Rng::seed_from_u64(seed);
    }
}

impl Handler for KernelHandler {
    fn handle(&mut self, effect: &Effect) -> Result<ModelValue, HandlerError> {
        if effect.family != EffectFamily::Kernel {
            return Err(HandlerError::unhandled(effect));
        }
        match effect.kind.as_str() {
            "seed" => {
                let n = match effect.args {
                    ModelValue::Int(n) => n,
                    _ => {
                        return Err(HandlerError::failed(effect, "expected Int argument"));
                    }
                };
                self.reseed(n as u64);
                Ok(ModelValue::Int(n))
            }
            "next" => {
                let raw: u64 = self.rng.random();
                // Mask to 63 bits so the result fits in a positive
                // i64 (the ModelValue::Int representation).
                let masked = (raw >> 1) as i64;
                Ok(ModelValue::Int(masked))
            }
            _ => Err(HandlerError::unhandled(effect)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_returns_the_seed_value() {
        let mut h = KernelHandler::new();
        let r = h
            .handle(&Effect::new(
                EffectFamily::Kernel,
                "seed",
                ModelValue::Int(42),
            ))
            .unwrap();
        assert_eq!(r, ModelValue::Int(42));
        assert_eq!(h.seed, 42);
    }

    #[test]
    fn next_produces_a_deterministic_sequence() {
        let mut h = KernelHandler::with_seed(123);
        let a = h
            .handle(&Effect::new(EffectFamily::Kernel, "next", ModelValue::Null))
            .unwrap();
        let b = h
            .handle(&Effect::new(EffectFamily::Kernel, "next", ModelValue::Null))
            .unwrap();
        let c = h
            .handle(&Effect::new(EffectFamily::Kernel, "next", ModelValue::Null))
            .unwrap();
        // No-uniqueness guarantee; we just assert determinism by
        // running the same seed twice and comparing.
        let mut h2 = KernelHandler::with_seed(123);
        let a2 = h2
            .handle(&Effect::new(EffectFamily::Kernel, "next", ModelValue::Null))
            .unwrap();
        let b2 = h2
            .handle(&Effect::new(EffectFamily::Kernel, "next", ModelValue::Null))
            .unwrap();
        let c2 = h2
            .handle(&Effect::new(EffectFamily::Kernel, "next", ModelValue::Null))
            .unwrap();
        assert_eq!(a, a2);
        assert_eq!(b, b2);
        assert_eq!(c, c2);
    }

    #[test]
    fn reseed_replays_the_same_prefix() {
        // seed(s); next; next; ... ; seed(s); next; ... yields the
        // same suffix as the first block.
        let mut h = KernelHandler::new();
        h.handle(&Effect::new(
            EffectFamily::Kernel,
            "seed",
            ModelValue::Int(7),
        ))
        .unwrap();
        let first: Vec<_> = (0..5)
            .map(|_| {
                h.handle(&Effect::new(EffectFamily::Kernel, "next", ModelValue::Null))
                    .unwrap()
            })
            .collect();
        // Re-seed with the same value.
        h.handle(&Effect::new(
            EffectFamily::Kernel,
            "seed",
            ModelValue::Int(7),
        ))
        .unwrap();
        let second: Vec<_> = (0..5)
            .map(|_| {
                h.handle(&Effect::new(EffectFamily::Kernel, "next", ModelValue::Null))
                    .unwrap()
            })
            .collect();
        assert_eq!(first, second);
    }

    #[test]
    fn different_seeds_produce_different_first_values() {
        let mut h1 = KernelHandler::with_seed(1);
        let mut h2 = KernelHandler::with_seed(2);
        let a = h1
            .handle(&Effect::new(EffectFamily::Kernel, "next", ModelValue::Null))
            .unwrap();
        let b = h2
            .handle(&Effect::new(EffectFamily::Kernel, "next", ModelValue::Null))
            .unwrap();
        assert_ne!(a, b, "different seeds must produce different first values");
    }

    #[test]
    fn next_values_are_nonnegative_integers() {
        // The 63-bit mask guarantees Int(>= 0).
        let mut h = KernelHandler::with_seed(0xdead_beef);
        for _ in 0..32 {
            let v = h
                .handle(&Effect::new(EffectFamily::Kernel, "next", ModelValue::Null))
                .unwrap();
            match v {
                ModelValue::Int(n) => assert!(n >= 0, "got negative: {n}"),
                other => panic!("expected Int, got {other:?}"),
            }
        }
    }

    #[test]
    fn unknown_kind_is_unhandled() {
        let mut h = KernelHandler::new();
        let err = h
            .handle(&Effect::new(
                EffectFamily::Kernel,
                "no_such_op",
                ModelValue::Null,
            ))
            .unwrap_err();
        assert!(matches!(err, HandlerError::Unhandled { .. }));
    }

    #[test]
    fn wrong_family_is_unhandled() {
        let mut h = KernelHandler::new();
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
    fn non_int_seed_fails() {
        let mut h = KernelHandler::new();
        let err = h
            .handle(&Effect::new(
                EffectFamily::Kernel,
                "seed",
                ModelValue::Str("not-int".into()),
            ))
            .unwrap_err();
        assert!(matches!(err, HandlerError::Failed { .. }));
    }
}
