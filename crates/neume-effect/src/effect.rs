//! Effect signature for neume's DSL.

use panproto_gat::{Operation, Sort, SortExpr, Theory};
use serde::{Deserialize, Serialize};

/// The nine effect families neume's evaluator dispatches over.
///
/// Each variant identifies an interpreter family that can participate in
/// a handler chain.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectFamily {
    /// Schedule operations (advance tick, emit event).
    Sched,
    /// Lens application via the registry.
    Lens,
    /// Recipe-bridge application via the registry.
    Bridge,
    /// Denote-to-schema emission (panproto Schema construction).
    Schema,
    /// Improv kernel evaluation (free-monad bookkeeping).
    Kernel,
    /// Recipe-registry lookup.
    Recipe,
    /// Bus routing.
    Bus,
    /// Parameter automation: set a named parameter's value either
    /// once (whole-piece constant) or via a piecewise-constant
    /// [`crate::ParamAutomation`] over tick ranges (mid-piece
    /// automation). The handler picks the active value per audio
    /// block via `ParamAutomation::at`.
    Param,
    /// Reproducible random draws.
    Rand,
}

impl EffectFamily {
    /// The lowercase tag this family uses in the panproto-gat theory.
    #[must_use]
    pub fn tag(self) -> &'static str {
        match self {
            Self::Sched => "sched",
            Self::Lens => "lens",
            Self::Bridge => "bridge",
            Self::Schema => "schema",
            Self::Kernel => "kernel",
            Self::Recipe => "recipe",
            Self::Bus => "bus",
            Self::Param => "param",
            Self::Rand => "rand",
        }
    }

    /// All families in canonical order.
    #[must_use]
    pub fn all() -> [Self; 9] {
        [
            Self::Sched,
            Self::Lens,
            Self::Bridge,
            Self::Schema,
            Self::Kernel,
            Self::Recipe,
            Self::Bus,
            Self::Param,
            Self::Rand,
        ]
    }
}

/// The specific operation within an effect family. Free-form string so
/// handlers can dispatch on it without `neume-effect` knowing every name
/// the family supports.
pub type EffectKind = String;

/// An effect to be interpreted by a [`crate::handler::Handler`]. Carries
/// the family, the specific kind, and an opaque argument payload
/// (a `serde_json::Value`-style untyped tree, restricted here to
/// `panproto_gat::ModelValue` so handlers compose with the panproto-gat
/// model surface).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Effect {
    /// Which family this effect belongs to.
    pub family: EffectFamily,
    /// The specific operation name (`"emit"`, `"apply_lens"`, etc.).
    pub kind: EffectKind,
    /// Untyped argument payload. Handlers downcast to their expected shape.
    pub args: panproto_gat::ModelValue,
}

impl Effect {
    /// Construct an effect.
    pub fn new(
        family: EffectFamily,
        kind: impl Into<String>,
        args: panproto_gat::ModelValue,
    ) -> Self {
        Self {
            family,
            kind: kind.into(),
            args,
        }
    }

    /// Construct a reproducible random-draw effect.
    ///
    /// `Int(upper)` requests a draw in `0..upper`; `Null` requests a
    /// nonnegative raw 63-bit draw.
    #[must_use]
    pub fn rand_draw(args: panproto_gat::ModelValue) -> Self {
        Self::new(EffectFamily::Rand, "draw", args)
    }

    /// Construct a `Param`-family Effect that sets the named
    /// parameter to a single constant value for the whole piece.
    ///
    /// Wire form: `Effect { family: Param, kind: name, args:
    /// Str("const:<value>") }`. The `"const:"` prefix distinguishes
    /// constants from automation payloads (which serialise as JSON
    /// objects) so [`Self::as_param_constant`] and
    /// [`Self::as_param_automation`] are total (non-overlapping)
    /// projections.
    #[must_use]
    pub fn param_constant(name: impl Into<String>, value: f64) -> Self {
        Self {
            family: EffectFamily::Param,
            kind: name.into(),
            args: panproto_gat::ModelValue::Str(format!("const:{value}")),
        }
    }

    /// Construct a `Param`-family Effect that sets the named
    /// parameter via a piecewise-constant
    /// [`crate::ParamAutomation`].
    ///
    /// Wire form: the automation is serialised into a `Str`
    /// (JSON-encoded) ModelValue. Handlers deserialise it and use
    /// `ParamAutomation::at(tick)` per audio block to choose the
    /// active value, holding the last value outside any segment.
    ///
    /// # Errors
    ///
    /// Panics if `serde_json::to_string` fails on the automation
    /// (cannot happen for a well-formed `ParamAutomation`).
    #[must_use]
    pub fn param_automation(name: impl Into<String>, automation: &crate::ParamAutomation) -> Self {
        let payload =
            serde_json::to_string(automation).expect("ParamAutomation serialises cleanly");
        Self {
            family: EffectFamily::Param,
            kind: name.into(),
            args: panproto_gat::ModelValue::Str(payload),
        }
    }

    /// If this is a `Param`-family Effect carrying a JSON-encoded
    /// `ParamAutomation`, decode and return it. Returns `None` for
    /// constant-value or non-param effects.
    #[must_use]
    pub fn as_param_automation(&self) -> Option<crate::ParamAutomation> {
        if !matches!(self.family, EffectFamily::Param) {
            return None;
        }
        let panproto_gat::ModelValue::Str(s) = &self.args else {
            return None;
        };
        // Constants use the `"const:<value>"` prefix; automation
        // payloads are JSON objects starting with `{`. Reject the
        // const-prefix shape so the two projections don't overlap.
        if s.starts_with("const:") {
            return None;
        }
        serde_json::from_str(s).ok()
    }

    /// If this is a `Param`-family Effect carrying a `"const:<f>"`
    /// payload, decode the constant float.
    #[must_use]
    pub fn as_param_constant(&self) -> Option<f64> {
        if !matches!(self.family, EffectFamily::Param) {
            return None;
        }
        let panproto_gat::ModelValue::Str(s) = &self.args else {
            return None;
        };
        let s = s.as_str();
        s.strip_prefix("const:").and_then(|t| t.parse::<f64>().ok())
    }
}

/// Sort name for the effect-result sort.
pub const RESULT_SORT: &str = "Result";

/// Build the canonical Effect Theory.
///
/// Has nine sorts (one per family) plus a `Result` sort, and a `perform`
/// operation per family (`perform_sched : Sched -> Result`, etc.). The
/// free-monad pure/bind structure that unifies the families is the
/// `Monad` theory parameterized by the `Effect` functor; that's a
/// separate composition layered on top, not part of `effect_theory`
/// itself.
///
/// No axioms: the effect signature is a pure data declaration; the
/// monad laws (left identity, right identity, associativity) are checked
/// against the parameterized monad in `neume_cat::theories::monad::theory`
/// once a concrete handler instantiates the Effect functor.
#[must_use]
pub fn effect_theory() -> Theory {
    let result = SortExpr::app(RESULT_SORT, Vec::new());

    let family_sort = |f: EffectFamily| {
        let name = match f {
            EffectFamily::Sched => "Sched",
            EffectFamily::Lens => "Lens",
            EffectFamily::Bridge => "Bridge",
            EffectFamily::Schema => "Schema",
            EffectFamily::Kernel => "Kernel",
            EffectFamily::Recipe => "Recipe",
            EffectFamily::Bus => "Bus",
            EffectFamily::Param => "Param",
            EffectFamily::Rand => "Rand",
        };
        Sort::simple(name)
    };

    let sorts = {
        let mut v = vec![Sort::simple(RESULT_SORT)];
        for f in EffectFamily::all() {
            v.push(family_sort(f));
        }
        v
    };

    let ops = EffectFamily::all()
        .iter()
        .map(|f| {
            let sort_name = match f {
                EffectFamily::Sched => "Sched",
                EffectFamily::Lens => "Lens",
                EffectFamily::Bridge => "Bridge",
                EffectFamily::Schema => "Schema",
                EffectFamily::Kernel => "Kernel",
                EffectFamily::Recipe => "Recipe",
                EffectFamily::Bus => "Bus",
                EffectFamily::Param => "Param",
                EffectFamily::Rand => "Rand",
            };
            let input = SortExpr::app(sort_name, Vec::new());
            Operation::unary(format!("perform_{}", f.tag()), "e", input, result.clone())
        })
        .collect();

    Theory::new("Effect", sorts, ops, Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effect_theory_has_ten_sorts_and_nine_ops() {
        let th = effect_theory();
        assert_eq!(&*th.name, "Effect");
        // 1 Result + 9 family sorts.
        assert_eq!(th.sorts.len(), 10);
        // 9 perform_* ops, one per family.
        assert_eq!(th.ops.len(), 9);
        for f in EffectFamily::all() {
            let op_name = format!("perform_{}", f.tag());
            assert!(th.has_op(&op_name), "missing op {op_name}");
        }
    }

    #[test]
    fn effect_family_tags_are_canonical() {
        assert_eq!(EffectFamily::Sched.tag(), "sched");
        assert_eq!(EffectFamily::Lens.tag(), "lens");
        assert_eq!(EffectFamily::Bridge.tag(), "bridge");
        assert_eq!(EffectFamily::Schema.tag(), "schema");
        assert_eq!(EffectFamily::Kernel.tag(), "kernel");
        assert_eq!(EffectFamily::Recipe.tag(), "recipe");
        assert_eq!(EffectFamily::Bus.tag(), "bus");
        assert_eq!(EffectFamily::Param.tag(), "param");
        assert_eq!(EffectFamily::Rand.tag(), "rand");
    }

    #[test]
    fn effect_constructor_round_trips_through_serde() {
        let e = Effect::new(
            EffectFamily::Lens,
            "apply",
            panproto_gat::ModelValue::Str("transpose".into()),
        );
        let json = serde_json::to_string(&e).unwrap();
        let e2: Effect = serde_json::from_str(&json).unwrap();
        assert_eq!(e, e2);
    }

    #[test]
    fn param_constant_constructor_round_trips() {
        let e = Effect::param_constant("gain", 0.8);
        assert_eq!(e.family, EffectFamily::Param);
        assert_eq!(e.kind, "gain");
        assert_eq!(e.as_param_constant(), Some(0.8));
        assert!(e.as_param_automation().is_none());
    }

    #[test]
    fn param_automation_constructor_round_trips() {
        use crate::param::{ParamAutomation, ParamSegment, TickRange};
        let auto = ParamAutomation::from_segments([
            ParamSegment::new(TickRange::new(0, 1920), 0.3),
            ParamSegment::new(TickRange::new(1920, 3840), 0.7),
        ])
        .unwrap();
        let e = Effect::param_automation("gain", &auto);
        assert_eq!(e.family, EffectFamily::Param);
        assert_eq!(e.kind, "gain");
        let decoded = e.as_param_automation().expect("decode");
        assert_eq!(decoded, auto);
        // Constant accessor returns None for automation effects.
        assert!(e.as_param_constant().is_none());
    }

    #[test]
    fn param_at_returns_segment_value_per_block() {
        // The handler-style consumption: per audio block, the param
        // automation returns the active value via `at(tick)`. Test
        // that the full pipeline (construct effect → serialise →
        // deserialise → query) produces correct per-tick values.
        use crate::param::{ParamAutomation, ParamSegment, TickRange};
        let auto = ParamAutomation::from_segments([
            ParamSegment::new(TickRange::new(0, 480), 0.2),
            ParamSegment::new(TickRange::new(480, 960), 0.6),
            ParamSegment::new(TickRange::new(960, 1440), 1.0),
        ])
        .unwrap();
        let e = Effect::param_automation("cutoff", &auto);
        let decoded = e.as_param_automation().unwrap();
        assert_eq!(decoded.at(0), 0.2);
        assert_eq!(decoded.at(240), 0.2);
        assert_eq!(decoded.at(480), 0.6);
        assert_eq!(decoded.at(720), 0.6);
        assert_eq!(decoded.at(960), 1.0);
        // After the last segment ends: hold the last value.
        assert_eq!(decoded.at(2000), 1.0);
    }

    #[test]
    fn non_param_family_accessors_return_none() {
        let e = Effect::new(
            EffectFamily::Lens,
            "humanize",
            panproto_gat::ModelValue::Str("0.5".into()),
        );
        assert!(e.as_param_constant().is_none());
        assert!(e.as_param_automation().is_none());
    }
}
