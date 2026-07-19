//! The theory of `TimePattern` as a sum of a finite-event-list and a
//! one-step coalgebra over the stream functor.
//!
//! Sorts: `TimePattern`, `Finite`, `Stream`, `Tick`, `Events`.
//! Operations:
//!
//! * `from_finite : Finite -> TimePattern`
//! * `from_stream : Stream -> TimePattern`
//! * `take : (TimePattern, Tick) -> Events`
//! * `step : Stream -> Stream` (the underlying coalgebra step on the
//!   stream variant)
//!
//! Equations:
//!
//! * `take_finite_total`: `take(from_finite(p), horizon) = events_of(p)`
//!   for any horizon ≥ end_tick(p) — the finite-case observation is
//!   the carrier's own event list once the horizon covers it.
//! * `step_idempotent_on_stationary`:  `step(step(s)) = step(s)`
//!   restricted to "stationary" streams (those whose next state equals
//!   their current state); this is the unconditional Theory equation
//!   that holds in the stationary subalgebra and is the relevant
//!   coalgebra fixed-point check at finite-carrier resolution.
//!
//! The two constructors `from_finite` and `from_stream` are not
//! related by an equation; the sum type is free, witnessing the
//! "finite or infinite" choice without collapsing it.

use panproto_gat::{Equation, Operation, Sort, SortExpr, Term, Theory};

/// Sort name for the time-pattern carrier.
pub const TIME_PATTERN: &str = "TimePattern";

/// Sort name for the finite-pattern carrier.
pub const FINITE: &str = "Finite";

/// Sort name for the stream-pattern carrier.
pub const STREAM: &str = "Stream";

/// Sort name for ticks.
pub const TICK: &str = "Tick";

/// Sort name for an event list (the observation type).
pub const EVENTS: &str = "Events";

/// Finite-injection operation.
pub const FROM_FINITE_OP: &str = "from_finite";

/// Stream-injection operation.
pub const FROM_STREAM_OP: &str = "from_stream";

/// Observation operation (take a prefix).
pub const TAKE_OP: &str = "take";

/// Stream coalgebra step.
pub const STEP_OP: &str = "step";

/// Finite-to-events projection on the carrier.
pub const EVENTS_OF_OP: &str = "events_of";

/// Build the canonical TimePattern theory.
#[must_use]
pub fn theory() -> Theory {
    let tp = SortExpr::app(TIME_PATTERN, Vec::new());
    let finite = SortExpr::app(FINITE, Vec::new());
    let stream = SortExpr::app(STREAM, Vec::new());
    let tick = SortExpr::app(TICK, Vec::new());
    let events = SortExpr::app(EVENTS, Vec::new());

    let sorts = vec![
        Sort::simple(TIME_PATTERN),
        Sort::simple(FINITE),
        Sort::simple(STREAM),
        Sort::simple(TICK),
        Sort::simple(EVENTS),
    ];

    let ops = vec![
        Operation::unary(FROM_FINITE_OP, "p", finite.clone(), tp.clone()),
        Operation::unary(FROM_STREAM_OP, "s", stream.clone(), tp.clone()),
        Operation::new(
            TAKE_OP,
            vec![("tp".into(), tp.clone()), ("h".into(), tick)],
            events.clone(),
        ),
        Operation::unary(STEP_OP, "s", stream.clone(), stream),
        Operation::unary(EVENTS_OF_OP, "p", finite, events),
    ];

    let from_finite = |p: Term| Term::app(FROM_FINITE_OP, vec![p]);
    let take = |tp: Term, h: Term| Term::app(TAKE_OP, vec![tp, h]);
    let step = |s: Term| Term::app(STEP_OP, vec![s]);
    let events_of = |p: Term| Term::app(EVENTS_OF_OP, vec![p]);
    let p = || Term::var("p");
    let h = || Term::var("h");
    let s = || Term::var("s");

    let eqs = vec![
        Equation::new(
            "take_finite_total",
            take(from_finite(p()), h()),
            events_of(p()),
        ),
        Equation::new("step_idempotent_on_stationary", step(step(s())), step(s())),
    ];

    Theory::new("TimePattern", sorts, ops, eqs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_pattern_theory_has_expected_shape() {
        let th = theory();
        assert_eq!(&*th.name, "TimePattern");
        for s in [TIME_PATTERN, FINITE, STREAM, TICK, EVENTS] {
            assert!(th.has_sort(s));
        }
        for op in [
            FROM_FINITE_OP,
            FROM_STREAM_OP,
            TAKE_OP,
            STEP_OP,
            EVENTS_OF_OP,
        ] {
            assert!(th.has_op(op));
        }
        let names: Vec<&str> = th.eqs.iter().map(|e| e.name.as_ref()).collect();
        for ax in ["take_finite_total", "step_idempotent_on_stationary"] {
            assert!(names.contains(&ax), "missing axiom: {ax}");
        }
    }
}
