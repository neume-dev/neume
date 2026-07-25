//! Theory of pointwise continuous-control signals.
//!
//! Signal addition and multiplication are commutative monoids, and sampling
//! is a homomorphism from those symbolic operations to pointwise value
//! operations.

use panproto_gat::{Equation, Operation, Sort, SortExpr, Term, Theory};

/// Signal-expression carrier.
pub const SIGNAL: &str = "Signal";
/// Query-tick carrier.
pub const TICK: &str = "Tick";
/// Sampled-value carrier.
pub const VALUE: &str = "Value";

/// Constant-zero signal.
pub const ZERO_OP: &str = "signal_zero";
/// Constant-one signal.
pub const ONE_OP: &str = "signal_one";
/// Pointwise signal addition.
pub const SUM_OP: &str = "signal_sum";
/// Pointwise signal multiplication.
pub const PRODUCT_OP: &str = "signal_product";
/// Observe a signal at a tick.
pub const SAMPLE_OP: &str = "sample";
/// Addition of sampled values.
pub const VALUE_SUM_OP: &str = "value_sum";
/// Multiplication of sampled values.
pub const VALUE_PRODUCT_OP: &str = "value_product";

/// Build the pointwise signal theory.
#[must_use]
pub fn theory() -> Theory {
    let signal = SortExpr::app(SIGNAL, Vec::new());
    let tick = SortExpr::app(TICK, Vec::new());
    let value = SortExpr::app(VALUE, Vec::new());
    let sorts = vec![
        Sort::simple(SIGNAL),
        Sort::simple(TICK),
        Sort::simple(VALUE),
    ];
    let operations = vec![
        Operation::nullary(ZERO_OP, signal.clone()),
        Operation::nullary(ONE_OP, signal.clone()),
        Operation::new(
            SUM_OP,
            vec![
                ("left".into(), signal.clone()),
                ("right".into(), signal.clone()),
            ],
            signal.clone(),
        ),
        Operation::new(
            PRODUCT_OP,
            vec![
                ("left".into(), signal.clone()),
                ("right".into(), signal.clone()),
            ],
            signal.clone(),
        ),
        Operation::new(
            SAMPLE_OP,
            vec![("signal".into(), signal), ("tick".into(), tick)],
            value.clone(),
        ),
        Operation::new(
            VALUE_SUM_OP,
            vec![
                ("left".into(), value.clone()),
                ("right".into(), value.clone()),
            ],
            value.clone(),
        ),
        Operation::new(
            VALUE_PRODUCT_OP,
            vec![
                ("left".into(), value.clone()),
                ("right".into(), value.clone()),
            ],
            value,
        ),
    ];

    let zero = || Term::app(ZERO_OP, Vec::new());
    let one = || Term::app(ONE_OP, Vec::new());
    let sum = |left, right| Term::app(SUM_OP, vec![left, right]);
    let product = |left, right| Term::app(PRODUCT_OP, vec![left, right]);
    let sample = |signal, tick| Term::app(SAMPLE_OP, vec![signal, tick]);
    let a = || Term::var("a");
    let b = || Term::var("b");
    let c = || Term::var("c");
    let tick = || Term::var("tick");

    let equations = vec![
        Equation::new("sum_left_identity", sum(zero(), a()), a()),
        Equation::new("sum_right_identity", sum(a(), zero()), a()),
        Equation::new(
            "sum_associativity",
            sum(sum(a(), b()), c()),
            sum(a(), sum(b(), c())),
        ),
        Equation::new("sum_commutativity", sum(a(), b()), sum(b(), a())),
        Equation::new("product_left_identity", product(one(), a()), a()),
        Equation::new("product_right_identity", product(a(), one()), a()),
        Equation::new(
            "product_associativity",
            product(product(a(), b()), c()),
            product(a(), product(b(), c())),
        ),
        Equation::new(
            "product_commutativity",
            product(a(), b()),
            product(b(), a()),
        ),
        Equation::new(
            "sample_sum",
            sample(sum(a(), b()), tick()),
            Term::app(VALUE_SUM_OP, vec![sample(a(), tick()), sample(b(), tick())]),
        ),
        Equation::new(
            "sample_product",
            sample(product(a(), b()), tick()),
            Term::app(
                VALUE_PRODUCT_OP,
                vec![sample(a(), tick()), sample(b(), tick())],
            ),
        ),
    ];
    Theory::new("Signal", sorts, operations, equations)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theory_carries_pointwise_monoid_and_sampling_laws() {
        let theory = theory();
        let names = theory
            .eqs
            .iter()
            .map(|equation| equation.name.as_ref())
            .collect::<Vec<_>>();
        for name in [
            "sum_associativity",
            "sum_commutativity",
            "product_associativity",
            "product_commutativity",
            "sample_sum",
            "sample_product",
        ] {
            assert!(names.contains(&name), "missing {name}");
        }
    }
}
