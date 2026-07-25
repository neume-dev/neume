//! Theory of random-access span-query patterns.
//!
//! `AdjacentPair` makes the locality law conditional by construction: its
//! carrier contains only composable adjacent spans. Period shifts commute with
//! observation for periodic queries.

use panproto_gat::{Equation, Operation, Sort, SortExpr, Term, Theory};

/// Query-pattern carrier sort.
pub const QUERY: &str = "Query";
/// Adjacent span-pair sort.
pub const ADJACENT_PAIR: &str = "AdjacentPair";
/// Tick-span sort.
pub const SPAN: &str = "Span";
/// Event-list observation sort.
pub const EVENTS: &str = "Events";
/// Period-multiple shift sort.
pub const SHIFT: &str = "Shift";

/// Observe a query over a span.
pub const QUERY_OP: &str = "query";
/// Select an adjacent pair's left span.
pub const LEFT_OP: &str = "left";
/// Select an adjacent pair's right span.
pub const RIGHT_OP: &str = "right";
/// Join an adjacent pair.
pub const JOIN_OP: &str = "join";
/// Concatenate two event lists.
pub const EVENTS_CONCAT_OP: &str = "events_concat";
/// Shift a span by a period multiple.
pub const SHIFT_SPAN_OP: &str = "shift_span";
/// Shift an event list by the same period multiple.
pub const SHIFT_EVENTS_OP: &str = "shift_events";

/// Build the locality and periodicity theory.
#[must_use]
pub fn theory() -> Theory {
    let query = SortExpr::app(QUERY, Vec::new());
    let pair = SortExpr::app(ADJACENT_PAIR, Vec::new());
    let span = SortExpr::app(SPAN, Vec::new());
    let events = SortExpr::app(EVENTS, Vec::new());
    let shift = SortExpr::app(SHIFT, Vec::new());
    let sorts = vec![
        Sort::simple(QUERY),
        Sort::simple(ADJACENT_PAIR),
        Sort::simple(SPAN),
        Sort::simple(EVENTS),
        Sort::simple(SHIFT),
    ];
    let operations = vec![
        Operation::new(
            QUERY_OP,
            vec![
                ("query".into(), query.clone()),
                ("span".into(), span.clone()),
            ],
            events.clone(),
        ),
        Operation::unary(LEFT_OP, "pair", pair.clone(), span.clone()),
        Operation::unary(RIGHT_OP, "pair", pair.clone(), span.clone()),
        Operation::unary(JOIN_OP, "pair", pair, span.clone()),
        Operation::new(
            EVENTS_CONCAT_OP,
            vec![
                ("left".into(), events.clone()),
                ("right".into(), events.clone()),
            ],
            events.clone(),
        ),
        Operation::new(
            SHIFT_SPAN_OP,
            vec![
                ("span".into(), span.clone()),
                ("shift".into(), shift.clone()),
            ],
            span,
        ),
        Operation::new(
            SHIFT_EVENTS_OP,
            vec![("events".into(), events.clone()), ("shift".into(), shift)],
            events,
        ),
    ];
    let q = || Term::var("q");
    let pair = || Term::var("pair");
    let span = || Term::var("span");
    let shift = || Term::var("shift");
    let observe = |query, span| Term::app(QUERY_OP, vec![query, span]);
    let equations = vec![
        Equation::new(
            "locality",
            observe(q(), Term::app(JOIN_OP, vec![pair()])),
            Term::app(
                EVENTS_CONCAT_OP,
                vec![
                    observe(q(), Term::app(LEFT_OP, vec![pair()])),
                    observe(q(), Term::app(RIGHT_OP, vec![pair()])),
                ],
            ),
        ),
        Equation::new(
            "periodicity",
            observe(q(), Term::app(SHIFT_SPAN_OP, vec![span(), shift()])),
            Term::app(SHIFT_EVENTS_OP, vec![observe(q(), span()), shift()]),
        ),
    ];
    Theory::new("QueryPattern", sorts, operations, equations)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_pattern_theory_has_both_laws() {
        let theory = theory();
        let names = theory
            .eqs
            .iter()
            .map(|equation| equation.name.as_ref())
            .collect::<Vec<_>>();
        assert!(names.contains(&"locality"));
        assert!(names.contains(&"periodicity"));
    }
}
