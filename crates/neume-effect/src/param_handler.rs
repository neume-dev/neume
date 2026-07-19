//! `ParamHandler` — operational interpreter for the `Param` effect
//! family.
//!
//! Consumes `Param`-family [`crate::Effect`]s through the
//! [`crate::Handler`] trait, storing each named parameter's payload
//! (constant or piecewise automation) in an internal registry.
//! Subsequent calls to [`ParamHandler::value_at`] resolve the
//! parameter's value at any tick:
//!
//! * If the parameter was set to a constant via
//!   [`crate::Effect::param_constant`], that constant is returned at
//!   every tick.
//! * If the parameter was set to a [`crate::ParamAutomation`] via
//!   [`crate::Effect::param_automation`], the automation's
//!   `at(tick)` query supplies the value (hold-last semantics
//!   outside any segment).
//! * Last write wins: if the same parameter is set twice (constant
//!   then automation, or vice versa), the second `Param` Effect
//!   replaces the first's entry entirely.
//!
//! ## Lens / monoid structure
//!
//! The parameter registry is a finite map `String → ParamValue` with
//! the last-write-wins semigroup (Haskell's `Last`-monoid). Combining
//! two `ParamHandler` snapshots is associative: `merge(a, merge(b,
//! c)) ≡ merge(merge(a, b), c)`. Empty handler is the identity.
//! Witnessed by `registry_is_last_write_wins_monoid`.
//!
//! ## Composition with other handlers
//!
//! `ParamHandler` rejects every non-`Param` Effect via
//! [`crate::HandlerError::Rejected`]. Compose with other family
//! handlers using [`crate::handler::Chain`] to build a unified
//! evaluator.

use std::collections::BTreeMap;

use panproto_gat::ModelValue;

use crate::effect::{Effect, EffectFamily};
use crate::handler::{Handler, HandlerError};
use crate::param::{ParamAutomation, Ticks};

/// One parameter's stored value: either a constant or a piecewise
/// automation. Internal to the handler's registry.
#[derive(Clone, Debug, PartialEq)]
pub enum ParamValue {
    /// A whole-piece constant.
    Constant(f64),
    /// A piecewise automation; queried at the active tick via
    /// `at(tick)`.
    Automation(ParamAutomation),
}

impl ParamValue {
    /// Resolve to the active value at `tick`.
    #[must_use]
    pub fn at(&self, tick: Ticks) -> f64 {
        match self {
            Self::Constant(v) => *v,
            Self::Automation(a) => a.at(tick),
        }
    }
}

/// Stateful handler for the `Param` effect family.
///
/// Stores every parameter the running `Term` sets. Audio-block code
/// queries [`Self::value_at`] per parameter name.
#[derive(Clone, Debug, Default)]
pub struct ParamHandler {
    /// Parameter registry: name → stored value.
    params: BTreeMap<String, ParamValue>,
}

impl ParamHandler {
    /// Construct an empty handler.
    #[must_use]
    pub fn new() -> Self {
        Self {
            params: BTreeMap::new(),
        }
    }

    /// Resolve a named parameter's value at `tick`. Returns `None`
    /// if the parameter has never been set.
    #[must_use]
    pub fn value_at(&self, name: &str, tick: Ticks) -> Option<f64> {
        self.params.get(name).map(|v| v.at(tick))
    }

    /// Whether a parameter with the given name has been registered.
    #[must_use]
    pub fn has_param(&self, name: &str) -> bool {
        self.params.contains_key(name)
    }

    /// Number of distinct parameters registered.
    #[must_use]
    pub fn len(&self) -> usize {
        self.params.len()
    }

    /// Whether the registry has no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.params.is_empty()
    }

    /// Read-only iteration over the registry, in alphabetical name
    /// order (BTreeMap default).
    pub fn iter(&self) -> impl Iterator<Item = (&str, &ParamValue)> {
        self.params.iter().map(|(k, v)| (k.as_str(), v))
    }

    /// Merge another handler's parameters in. Right-biased:
    /// conflicting names take the value from `other`. This is the
    /// `Last`-monoid semigroup operation used for handler
    /// composition.
    #[must_use]
    pub fn merge(mut self, other: ParamHandler) -> ParamHandler {
        for (k, v) in other.params {
            self.params.insert(k, v);
        }
        self
    }

    /// Directly insert a parameter (bypassing the `handle` path).
    /// Used by handler composition and by tests that prefill the
    /// registry.
    pub fn set(&mut self, name: impl Into<String>, value: ParamValue) {
        self.params.insert(name.into(), value);
    }
}

impl Handler for ParamHandler {
    fn handle(&mut self, effect: &Effect) -> Result<ModelValue, HandlerError> {
        if !matches!(effect.family, EffectFamily::Param) {
            return Err(HandlerError::Rejected(format!(
                "ParamHandler does not accept effects from family `{}`",
                effect.family.tag()
            )));
        }
        // Decode the wire form: constant (`Str("const:<float>")`) or
        // automation (JSON-encoded `Str`).
        let value = if let Some(c) = effect.as_param_constant() {
            ParamValue::Constant(c)
        } else if let Some(a) = effect.as_param_automation() {
            ParamValue::Automation(a)
        } else {
            return Err(HandlerError::Rejected(format!(
                "ParamHandler: Param Effect `{}` has unrecognised payload shape",
                effect.kind
            )));
        };
        self.params.insert(effect.kind.clone(), value);
        Ok(ModelValue::Null)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handler::run;
    use crate::param::{ParamSegment, TickRange};
    use crate::term::Term;

    const QUARTER: Ticks = 480;
    const BAR: Ticks = QUARTER * 4;

    #[test]
    fn empty_handler_returns_none_for_missing_param() {
        let h = ParamHandler::new();
        assert_eq!(h.value_at("gain", 0), None);
        assert!(h.is_empty());
    }

    #[test]
    fn handle_constant_effect_registers_value() {
        let mut h = ParamHandler::new();
        let e = Effect::param_constant("gain", 0.7);
        h.handle(&e).unwrap();
        assert_eq!(h.value_at("gain", 0), Some(0.7));
        assert_eq!(h.value_at("gain", 10 * BAR), Some(0.7));
        assert_eq!(h.len(), 1);
    }

    #[test]
    fn handle_automation_effect_registers_piecewise_value() {
        let mut h = ParamHandler::new();
        let auto = ParamAutomation::from_segments([
            ParamSegment::new(TickRange::new(0, BAR), 0.3),
            ParamSegment::new(TickRange::new(BAR, 2 * BAR), 0.9),
        ])
        .unwrap();
        let e = Effect::param_automation("cutoff", &auto);
        h.handle(&e).unwrap();
        // Per-tick values follow the automation.
        assert_eq!(h.value_at("cutoff", 0), Some(0.3));
        assert_eq!(h.value_at("cutoff", BAR / 2), Some(0.3));
        assert_eq!(h.value_at("cutoff", BAR), Some(0.9));
        assert_eq!(h.value_at("cutoff", 3 * BAR / 2), Some(0.9));
        // After last segment ends: hold last value.
        assert_eq!(h.value_at("cutoff", 5 * BAR), Some(0.9));
    }

    #[test]
    fn handle_rejects_non_param_family_effects() {
        let mut h = ParamHandler::new();
        let e = Effect::new(
            EffectFamily::Lens,
            "humanize",
            panproto_gat::ModelValue::Str("0.5".into()),
        );
        let err = h.handle(&e).unwrap_err();
        assert!(matches!(err, HandlerError::Rejected(_)));
    }

    #[test]
    fn last_write_wins_per_parameter_name() {
        let mut h = ParamHandler::new();
        h.handle(&Effect::param_constant("gain", 0.5)).unwrap();
        h.handle(&Effect::param_constant("gain", 0.9)).unwrap();
        assert_eq!(h.value_at("gain", 0), Some(0.9));
        assert_eq!(h.len(), 1);
    }

    #[test]
    fn constant_then_automation_replaces_entry_with_automation() {
        let mut h = ParamHandler::new();
        h.handle(&Effect::param_constant("cutoff", 100.0)).unwrap();
        let auto =
            ParamAutomation::from_segments([ParamSegment::new(TickRange::new(0, BAR), 5000.0)])
                .unwrap();
        h.handle(&Effect::param_automation("cutoff", &auto))
            .unwrap();
        // Automation supplied a value at tick 0; constant overridden.
        assert_eq!(h.value_at("cutoff", 0), Some(5000.0));
    }

    #[test]
    fn registry_is_last_write_wins_monoid() {
        // Associativity: merge(a, merge(b, c)) ≡ merge(merge(a, b), c).
        let mut a = ParamHandler::new();
        a.handle(&Effect::param_constant("x", 1.0)).unwrap();
        a.handle(&Effect::param_constant("y", 1.0)).unwrap();
        let mut b = ParamHandler::new();
        b.handle(&Effect::param_constant("y", 2.0)).unwrap();
        b.handle(&Effect::param_constant("z", 2.0)).unwrap();
        let mut c = ParamHandler::new();
        c.handle(&Effect::param_constant("z", 3.0)).unwrap();
        c.handle(&Effect::param_constant("w", 3.0)).unwrap();

        let abc1 = a.clone().merge(b.clone()).merge(c.clone());
        let abc2 = a.clone().merge(b.clone().merge(c.clone()));
        // Compare via per-parameter resolution at tick 0.
        for name in ["x", "y", "z", "w"] {
            assert_eq!(
                abc1.value_at(name, 0),
                abc2.value_at(name, 0),
                "associativity violated at `{name}`"
            );
        }
        // Identity: merge with empty is identity.
        let e = ParamHandler::new();
        let left_id = e.clone().merge(a.clone());
        let right_id = a.clone().merge(e);
        for name in ["x", "y"] {
            assert_eq!(left_id.value_at(name, 0), a.value_at(name, 0));
            assert_eq!(right_id.value_at(name, 0), a.value_at(name, 0));
        }
    }

    /// End-to-end: drive a `Term` containing multiple `Param`
    /// Effects through `run` and verify the resulting handler state.
    /// Uses `Term::perform` (the public smart constructor) plus
    /// `bind` to thread the second effect after the first.
    #[test]
    fn term_run_drives_param_effects_into_handler() {
        let auto = ParamAutomation::from_segments([
            ParamSegment::new(TickRange::new(0, BAR), 500.0),
            ParamSegment::new(TickRange::new(BAR, 2 * BAR), 2000.0),
        ])
        .unwrap();
        let auto_cloned = auto.clone();
        let term: Term<()> = Term::perform(Effect::param_constant("gain", 0.6), |_| ())
            .bind(move |_| Term::perform(Effect::param_automation("lpf", &auto_cloned), |_| ()));
        let mut handler = ParamHandler::new();
        run(term, &mut handler).unwrap();
        assert_eq!(handler.value_at("gain", 0), Some(0.6));
        assert_eq!(handler.value_at("lpf", BAR / 2), Some(500.0));
        assert_eq!(handler.value_at("lpf", BAR), Some(2000.0));
        assert_eq!(handler.value_at("lpf", 5 * BAR), Some(2000.0)); // hold-last
        assert_eq!(handler.len(), 2);
    }

    /// Composition with `TracingHandler` via `Chain`: Param goes to
    /// the ParamHandler, everything else falls through to the tracer.
    #[test]
    fn chain_composition_routes_param_to_handler_and_others_to_trace() {
        use crate::handler::{Chain, TracingHandler};
        let mut chain = Chain::new(ParamHandler::new(), TracingHandler::new());
        chain.handle(&Effect::param_constant("gain", 0.5)).unwrap();
        chain
            .handle(&Effect::new(
                EffectFamily::Lens,
                "humanize",
                panproto_gat::ModelValue::Null,
            ))
            .unwrap();
        // Param-handler captured the gain.
        assert_eq!(chain.first.value_at("gain", 0), Some(0.5));
        // TracingHandler captured the lens effect.
        assert_eq!(chain.second.trace.len(), 1);
        assert_eq!(chain.second.trace[0].family, EffectFamily::Lens);
    }

    #[test]
    fn iter_visits_every_registered_parameter() {
        let mut h = ParamHandler::new();
        h.handle(&Effect::param_constant("b", 2.0)).unwrap();
        h.handle(&Effect::param_constant("a", 1.0)).unwrap();
        h.handle(&Effect::param_constant("c", 3.0)).unwrap();
        // BTreeMap iteration is alphabetical.
        let names: Vec<&str> = h.iter().map(|(k, _)| k).collect();
        assert_eq!(names, vec!["a", "b", "c"]);
    }

    #[test]
    fn malformed_param_payload_is_rejected() {
        let mut h = ParamHandler::new();
        // A Param-family Effect with an unrecognised payload shape:
        // a bare Int (neither "const:" string nor JSON automation).
        let bad = Effect::new(
            EffectFamily::Param,
            "weird",
            panproto_gat::ModelValue::Int(42),
        );
        let err = h.handle(&bad).unwrap_err();
        assert!(matches!(err, HandlerError::Rejected(_)));
        // Registry unchanged.
        assert!(h.is_empty());
    }

    use proptest::prelude::*;

    fn handler_from(kvs: &[(String, f64)]) -> ParamHandler {
        let mut h = ParamHandler::new();
        for (k, v) in kvs {
            h.set(k.clone(), ParamValue::Constant(*v));
        }
        h
    }

    /// Two constant-only handlers agree iff every name in their union
    /// resolves to the same value (constants are tick-independent, so
    /// tick 0 suffices).
    fn handlers_agree(a: &ParamHandler, b: &ParamHandler) -> bool {
        let mut names: Vec<String> = a.iter().map(|(k, _)| k.to_owned()).collect();
        names.extend(b.iter().map(|(k, _)| k.to_owned()));
        names.sort();
        names.dedup();
        names.iter().all(|n| a.value_at(n, 0) == b.value_at(n, 0))
    }

    fn kvs_strategy() -> impl Strategy<Value = Vec<(String, f64)>> {
        prop::collection::vec(
            (
                prop::sample::select(vec!["a", "b", "c", "d"]).prop_map(str::to_owned),
                -100.0_f64..100.0,
            ),
            0..6,
        )
    }

    proptest! {
        /// `merge` is the associative binary operation of the
        /// last-write-wins registry monoid: `merge(merge(a, b), c)`
        /// resolves every parameter to the same value as `merge(a,
        /// merge(b, c))`, including names that collide across all three
        /// operands (right operand wins).
        #[test]
        fn merge_is_associative_prop(
            av in kvs_strategy(),
            bv in kvs_strategy(),
            cv in kvs_strategy(),
        ) {
            let a = handler_from(&av);
            let b = handler_from(&bv);
            let c = handler_from(&cv);
            let left = a.clone().merge(b.clone()).merge(c.clone());
            let right = a.clone().merge(b.clone().merge(c.clone()));
            prop_assert!(handlers_agree(&left, &right));
        }

        /// The empty handler is a two-sided identity for `merge`.
        #[test]
        fn empty_is_merge_identity_prop(av in kvs_strategy()) {
            let a = handler_from(&av);
            let left = ParamHandler::new().merge(a.clone());
            let right = a.clone().merge(ParamHandler::new());
            prop_assert!(handlers_agree(&left, &a));
            prop_assert!(handlers_agree(&right, &a));
        }
    }
}
