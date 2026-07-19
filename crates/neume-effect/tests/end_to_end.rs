//! End-to-end integration tests for the unified evaluator: build a Term
//! that exercises multiple effect families, drive it through a composed
//! handler chain, and verify the result + the per-handler traces.

use neume_effect::{
    Effect, EffectFamily, Handler, HandlerError, Term, effect_theory,
    handler::{Chain, FamilyHandler, TracingHandler},
    run,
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
            Effect::new(
                EffectFamily::Lens,
                "apply",
                ModelValue::Str("transpose".into()),
            ),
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

// ---------------------------------------------------------------------------
// Handler-composition monoid laws: NeverHandler is identity, Chain is
// associative on observable traces.
// ---------------------------------------------------------------------------

/// A handler that records every effect it observes into a shared buffer
/// and returns Null.
struct LogHandler {
    pub log: Vec<Effect>,
}

impl LogHandler {
    fn new() -> Self {
        Self { log: Vec::new() }
    }
}

impl Handler for LogHandler {
    fn handle(&mut self, effect: &Effect) -> Result<ModelValue, HandlerError> {
        self.log.push(effect.clone());
        Ok(ModelValue::Null)
    }
}

fn sample_term() -> Term<()> {
    let e1 = Effect::new(EffectFamily::Sched, "advance", ModelValue::Int(1));
    let e2 = Effect::new(EffectFamily::Lens, "transpose", ModelValue::Int(5));
    let e3 = Effect::new(EffectFamily::Bus, "route", ModelValue::Null);
    Term::perform(e1, |_| ())
        .bind(move |_| Term::perform(e2, |_| ()))
        .bind(move |_| Term::perform(e3, |_| ()))
}

#[test]
fn never_handler_is_right_identity_of_chain() {
    let log = LogHandler::new();
    let mut h = neume_effect::Chain::new(log, neume_effect::NeverHandler);
    run(sample_term(), &mut h).expect("run ok");
    // The log handler observed all three effects; NeverHandler saw
    // nothing because every effect was handled by the first branch.
    assert_eq!(h.first.log.len(), 3);
}

#[test]
fn never_handler_is_left_identity_of_chain() {
    let log = LogHandler::new();
    let mut h = neume_effect::Chain::new(neume_effect::NeverHandler, log);
    run(sample_term(), &mut h).expect("run ok");
    // Every effect bounced off NeverHandler and was delivered to the
    // log handler unchanged.
    assert_eq!(h.second.log.len(), 3);
}

#[test]
fn chain_is_associative_on_trace() {
    // Use three FamilyHandler-restricted log handlers; together they
    // partition the effect families, and any associative regrouping
    // must produce the same per-family observation counts.
    let sched_inner = LogHandler::new();
    let lens_inner = LogHandler::new();
    let bus_inner = LogHandler::new();

    let mut left = neume_effect::Chain::new(
        neume_effect::Chain::new(
            FamilyHandler::new(EffectFamily::Sched, sched_inner),
            FamilyHandler::new(EffectFamily::Lens, lens_inner),
        ),
        FamilyHandler::new(EffectFamily::Bus, bus_inner),
    );
    run(sample_term(), &mut left).expect("left ok");

    let sched_inner2 = LogHandler::new();
    let lens_inner2 = LogHandler::new();
    let bus_inner2 = LogHandler::new();

    let mut right = neume_effect::Chain::new(
        FamilyHandler::new(EffectFamily::Sched, sched_inner2),
        neume_effect::Chain::new(
            FamilyHandler::new(EffectFamily::Lens, lens_inner2),
            FamilyHandler::new(EffectFamily::Bus, bus_inner2),
        ),
    );
    run(sample_term(), &mut right).expect("right ok");

    // Each side observed exactly one effect per family.
    assert_eq!(left.first.first.inner.log.len(), 1);
    assert_eq!(left.first.second.inner.log.len(), 1);
    assert_eq!(left.second.inner.log.len(), 1);
    assert_eq!(right.first.inner.log.len(), 1);
    assert_eq!(right.second.first.inner.log.len(), 1);
    assert_eq!(right.second.second.inner.log.len(), 1);
}

#[test]
fn never_handler_alone_rejects_every_effect() {
    let mut h = neume_effect::NeverHandler;
    let effect = Effect::new(EffectFamily::Sched, "advance", ModelValue::Int(1));
    assert!(h.handle(&effect).is_err());
}

#[test]
fn all_four_production_handlers_compose_into_a_full_dispatch_stack() {
    use neume_effect::{BridgeHandler, KernelHandler, LensHandler, SchedHandler};

    // Build a Term that exercises every production family in order.
    let term: Term<Vec<i64>> = Term::perform(
        Effect::new(EffectFamily::Sched, "advance", ModelValue::Int(10)),
        |v| match v {
            ModelValue::Int(n) => vec![n],
            _ => panic!("expected Int"),
        },
    )
    .bind(|prefix| {
        Term::perform(
            Effect::new(
                EffectFamily::Lens,
                "apply",
                ModelValue::Str("transpose".into()),
            ),
            move |_| prefix,
        )
    })
    .bind(|prefix| {
        Term::perform(
            Effect::new(
                EffectFamily::Bridge,
                "apply",
                ModelValue::Str("a_to_b".into()),
            ),
            move |_| prefix,
        )
    })
    .bind(|prefix| {
        Term::perform(
            Effect::new(EffectFamily::Kernel, "seed", ModelValue::Int(42)),
            move |_| prefix,
        )
    })
    .bind(|mut prefix| {
        Term::perform(
            Effect::new(EffectFamily::Kernel, "next", ModelValue::Null),
            move |v| match v {
                ModelValue::Int(n) => {
                    prefix.push(n);
                    prefix
                }
                _ => panic!("expected Int from next"),
            },
        )
    });

    // Chain all four production handlers; per-family dispatch is by
    // the handler's own family check.
    let mut chain = neume_effect::Chain::new(
        SchedHandler::new(),
        neume_effect::Chain::new(
            LensHandler::new(),
            neume_effect::Chain::new(BridgeHandler::new(), KernelHandler::new()),
        ),
    );

    let result = run(term, &mut chain).expect("run ok");
    // The result is [tick_after_advance=10, kernel_next_value].
    assert_eq!(result.len(), 2);
    assert_eq!(result[0], 10);
    assert!(result[1] >= 0, "kernel next must be non-negative");

    // Each handler's internal log reflects its single dispatch.
    assert_eq!(chain.first.tick, 10);
    assert_eq!(chain.second.first.applied, vec!["transpose"]);
    assert_eq!(chain.second.second.first.applied, vec!["a_to_b"]);
    assert_eq!(chain.second.second.second.seed, 42);
}
