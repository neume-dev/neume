//! End-to-end integration tests for the unified evaluator: build a Term
//! that exercises multiple effect families, drive it through a composed
//! handler chain, and verify the result + the per-handler traces.

use neume_effect::{
    Effect, EffectFamily, Handler, HandlerError, Term, effect_theory, run,
    handler::{Chain, FamilyHandler, TracingHandler},
};
use panproto_gat::ModelValue;

/// A handler that pretends to be the Sched interpreter: it accepts
/// `advance(n)` effects and accumulates the total advance into a counter,
/// returning the new counter as the effect result.
struct SchedHandler {
    pub tick: i64,
}

impl SchedHandler {
    fn new() -> Self {
        Self { tick: 0 }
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
        if effect.kind != "advance" {
            return Err(HandlerError::Rejected(format!(
                "SchedHandler unknown kind: {}",
                effect.kind
            )));
        }
        let n = match effect.args {
            ModelValue::Int(n) => n,
            _ => return Err(HandlerError::Rejected("advance: expected Int".into())),
        };
        self.tick += n;
        Ok(ModelValue::Int(self.tick))
    }
}

/// A handler that pretends to be the Lens interpreter: it accepts
/// `apply(name)` effects and returns a stub success.
struct LensHandler {
    pub applied: Vec<String>,
}

impl LensHandler {
    fn new() -> Self {
        Self {
            applied: Vec::new(),
        }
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
        let name = match &effect.args {
            ModelValue::Str(s) => s.clone(),
            _ => return Err(HandlerError::Rejected("lens: expected Str".into())),
        };
        self.applied.push(name.clone());
        Ok(ModelValue::Str(format!("applied:{name}")))
    }
}

#[test]
fn unified_evaluator_drives_multi_family_term_through_chain() {
    // Build a Term: advance(10) ; advance(5) ; apply("transpose") ; pure(0).
    let term: Term<i64> = Term::perform(
        Effect::new(EffectFamily::Sched, "advance", ModelValue::Int(10)),
        |_| 0,
    )
    .bind(|_| {
        Term::perform(
            Effect::new(EffectFamily::Sched, "advance", ModelValue::Int(5)),
            |v| match v {
                ModelValue::Int(n) => n,
                _ => 0,
            },
        )
    })
    .bind(|tick| {
        Term::perform(
            Effect::new(EffectFamily::Lens, "apply", ModelValue::Str("transpose".into())),
            move |_| tick,
        )
    });

    // Chain: SchedHandler first; falls through to LensHandler on rejection.
    let sched = SchedHandler::new();
    let lens = LensHandler::new();
    let mut chain = Chain::new(sched, lens);

    let final_tick = run(term, &mut chain).expect("run ok");
    assert_eq!(final_tick, 15, "sched accumulated 10+5 = 15");

    // Inner handler observed two advances; lens handler observed one apply.
    assert_eq!(chain.first.tick, 15);
    assert_eq!(chain.second.applied, vec!["transpose".to_owned()]);
}

#[test]
fn unrecognized_effect_propagates_as_rejection() {
    // Build a term that fires a Bridge effect; we install only Sched + Lens
    // handlers, so the chain rejects.
    let term: Term<i64> = Term::perform(
        Effect::new(EffectFamily::Bridge, "translate", ModelValue::Null),
        |_| 0,
    );
    let mut chain = Chain::new(SchedHandler::new(), LensHandler::new());
    let err = run(term, &mut chain).unwrap_err();
    matches!(err, HandlerError::Rejected(_));
}

#[test]
fn family_handler_isolates_per_family_dispatch() {
    // Wrap SchedHandler in a FamilyHandler so it explicitly only accepts
    // Sched, and pair with a tracing fallback.
    let sched = FamilyHandler::new(EffectFamily::Sched, SchedHandler::new());
    let trace = TracingHandler::new();
    let mut chain = Chain::new(sched, trace);

    let term: Term<i64> = Term::perform(
        Effect::new(EffectFamily::Sched, "advance", ModelValue::Int(3)),
        |v| match v {
            ModelValue::Int(n) => n,
            _ => 0,
        },
    )
    .bind(|tick| {
        Term::perform(
            Effect::new(EffectFamily::Bus, "route", ModelValue::Null),
            move |_| tick,
        )
    });

    let final_tick = run(term, &mut chain).expect("run ok");
    assert_eq!(final_tick, 3);
    // Sched got its one advance; trace fallback got the Bus route.
    assert_eq!(chain.first.inner.tick, 3);
    assert_eq!(chain.second.trace.len(), 1);
    assert_eq!(chain.second.trace[0].family, EffectFamily::Bus);
}

#[test]
fn effect_theory_supplies_one_op_per_family() {
    let th = effect_theory();
    for f in EffectFamily::all() {
        let name = format!("perform_{}", f.tag());
        assert!(th.has_op(&name), "expected op {name} in Effect theory");
    }
    // 8 families: sched, lens, bridge, schema, kernel, recipe, bus,
    // and the time-range-keyed param family added by the R8 extension.
    assert_eq!(th.ops.len(), 8);
}
