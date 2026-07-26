//! Sequential effect `Term` over the [`crate::Effect`] signature.
//!
//! The standard free-term shape: `Pure(value)` holds a final result;
//! `Impure(effect, continuation)` holds an effect to perform and a
//! continuation describing what to do with its result.
//!
//! The concrete monad laws are tested observationally with deterministic
//! scripted handlers. See [`crate::observe`] and [`crate::ScriptedHandler`].
//! This crate does not infer those laws from a separate algebra or category
//! implementation.

use crate::effect::Effect;
use panproto_gat::ModelValue;

/// A sequential free-term encoding over the effect signature.
///
/// `R` is the result type the term ultimately produces; the continuation
/// receives a `ModelValue` (the untyped effect result) and decides what
/// term to run next.
pub enum Term<R> {
    /// A finished computation carrying its result.
    Pure(R),
    /// An effect to perform plus a continuation.
    Impure {
        /// The effect to perform.
        effect: Effect,
        /// Continuation: given the effect's result, produce the next term.
        continuation: Box<dyn FnOnce(ModelValue) -> Term<R> + Send>,
    },
}

impl<R> std::fmt::Debug for Term<R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Pure(_) => f.debug_tuple("Pure").field(&"<value>").finish(),
            Self::Impure { effect, .. } => f
                .debug_struct("Impure")
                .field("effect", effect)
                .field("continuation", &"<fn>")
                .finish(),
        }
    }
}

impl<R: 'static + Send> Term<R> {
    /// Lift a value into a `Pure` term: the monadic `return` / `pure`.
    pub fn pure_value(r: R) -> Self {
        Self::Pure(r)
    }

    /// Construct one effect request with a continuation that may itself
    /// produce more requests.
    ///
    /// This is the primitive reusable hook for interpreters that need to
    /// construct a multi-effect term directly. [`Self::perform`] is the
    /// special case whose continuation immediately returns [`Self::Pure`].
    pub fn request(
        effect: Effect,
        continuation: impl FnOnce(ModelValue) -> Term<R> + Send + 'static,
    ) -> Self {
        Self::Impure {
            effect,
            continuation: Box::new(continuation),
        }
    }

    /// Lift an effect into an `Impure` term whose continuation just returns
    /// the effect's `ModelValue` result mapped through `f`.
    pub fn perform(effect: Effect, f: impl FnOnce(ModelValue) -> R + Send + 'static) -> Self {
        Self::request(effect, |value| Self::Pure(f(value)))
    }

    /// Monadic bind: `bind(m, k) = match m { Pure(x) => k(x), Impure(e, c) => Impure(e, λv. bind(c(v), k)) }`.
    pub fn bind<S: 'static + Send>(self, k: impl FnOnce(R) -> Term<S> + Send + 'static) -> Term<S> {
        match self {
            Self::Pure(r) => k(r),
            Self::Impure {
                effect,
                continuation,
            } => Term::Impure {
                effect,
                continuation: Box::new(move |v| continuation(v).bind(k)),
            },
        }
    }
}

impl Term<ModelValue> {
    /// Lift a reproducible random draw into the free effect term.
    #[must_use]
    pub fn rand_draw(args: ModelValue) -> Self {
        Self::perform(crate::Effect::rand_draw(args), |value| value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::EffectFamily;

    #[test]
    fn pure_then_bind_is_left_identity() {
        // bind(pure(x), k) ≡ k(x): demonstrated by extracting the resulting
        // pure value from a one-shot kernel-perform-style term.
        let term: Term<i32> = Term::pure_value(7).bind(|x| Term::pure_value(x + 1));
        match term {
            Term::Pure(v) => assert_eq!(v, 8),
            Term::Impure { .. } => panic!("expected Pure after pure-bind"),
        }
    }

    #[test]
    fn bind_then_pure_is_right_identity() {
        // bind(m, pure) ≡ m: demonstrated with a pure-only m.
        let term: Term<i32> = Term::pure_value(42).bind(Term::pure_value);
        match term {
            Term::Pure(v) => assert_eq!(v, 42),
            Term::Impure { .. } => panic!("expected Pure"),
        }
    }

    #[test]
    fn impure_carries_effect_through() {
        let eff = Effect::new(EffectFamily::Transform, "transpose", ModelValue::Int(5));
        let term: Term<i32> = Term::perform(eff.clone(), |v| match v {
            ModelValue::Int(n) => n as i32,
            _ => 0,
        });
        match term {
            Term::Impure { effect, .. } => assert_eq!(effect, eff),
            Term::Pure(_) => panic!("expected Impure"),
        }
    }

    #[test]
    fn bind_chains_impure_continuations() {
        let eff = Effect::new(EffectFamily::Sched, "advance", ModelValue::Int(10));
        // perform(eff, identity) then bind(_, k) should still be Impure
        // carrying the same effect at the head: the bind just composes
        // the continuations.
        let term: Term<i32> = Term::perform(eff.clone(), |v| match v {
            ModelValue::Int(n) => n as i32,
            _ => 0,
        })
        .bind(|x| Term::pure_value(x + 100));
        match term {
            Term::Impure { effect, .. } => assert_eq!(effect, eff),
            Term::Pure(_) => panic!("expected Impure"),
        }
    }

    #[test]
    fn rand_draw_lifts_the_rand_effect() {
        let term = Term::rand_draw(ModelValue::Int(12));
        match term {
            Term::Impure { effect, .. } => {
                assert_eq!(effect.family, EffectFamily::Rand);
                assert_eq!(effect.kind, "draw");
                assert_eq!(effect.args, ModelValue::Int(12));
            }
            Term::Pure(_) => panic!("expected Impure"),
        }
    }
}
