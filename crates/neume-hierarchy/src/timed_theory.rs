//! Equational theory for weighted-span allocation.
//!
//! The carrier restriction on `WeightVector` is a non-empty vector of
//! non-negative integers.  Under that restriction, largest-remainder
//! allocation satisfies the defining TimeTree equation:
//!
//! ```text
//! total(allocate(length, weights)) = length
//! ```
//!
//! This is the no-drift law that makes recursive [`crate::TimeTree`]
//! realisation cover every parent span exactly.

use panproto_gat::{Equation, Operation, Sort, SortExpr, Term, Theory};

/// Parent-span length carrier.
pub const SPAN_LENGTH_SORT: &str = "SpanLength";
/// Non-empty integer weight-vector carrier.
pub const WEIGHT_VECTOR_SORT: &str = "WeightVector";
/// Allocated child-length vector carrier.
pub const ALLOCATION_SORT: &str = "Allocation";
/// Largest-remainder allocation operation.
pub const ALLOCATE_OP: &str = "allocate";
/// Sum an allocated child-length vector.
pub const TOTAL_OP: &str = "total";

/// Build the weighted-span allocation theory.
#[must_use]
pub fn time_tree_theory() -> Theory {
    let length = SortExpr::app(SPAN_LENGTH_SORT, Vec::new());
    let weights = SortExpr::app(WEIGHT_VECTOR_SORT, Vec::new());
    let allocation = SortExpr::app(ALLOCATION_SORT, Vec::new());
    let operations = vec![
        Operation::new(
            ALLOCATE_OP,
            vec![
                ("length".into(), length.clone()),
                ("weights".into(), weights),
            ],
            allocation.clone(),
        ),
        Operation::unary(TOTAL_OP, "allocation", allocation, length),
    ];
    let allocate = |length, weights| Term::app(ALLOCATE_OP, vec![length, weights]);
    let total = |value| Term::app(TOTAL_OP, vec![value]);
    let equations = vec![Equation::new(
        "exact_coverage",
        total(allocate(Term::var("length"), Term::var("weights"))),
        Term::var("length"),
    )];
    Theory::new(
        "TimeTreeAllocation",
        vec![
            Sort::simple(SPAN_LENGTH_SORT),
            Sort::simple(WEIGHT_VECTOR_SORT),
            Sort::simple(ALLOCATION_SORT),
        ],
        operations,
        equations,
    )
}

#[cfg(test)]
mod tests {
    use neume_core::TickRange;
    use panproto_gat::{GatError, Model, ModelValue, check_model};

    use super::*;
    use crate::allocate_weighted_spans;

    fn decode_int(value: &ModelValue, label: &str) -> Result<i64, GatError> {
        match value {
            ModelValue::Int(value) => Ok(*value),
            _ => Err(GatError::ModelError(format!("{label} must be an integer"))),
        }
    }

    fn decode_list(value: &ModelValue, label: &str) -> Result<Vec<i64>, GatError> {
        match value {
            ModelValue::List(values) => values
                .iter()
                .map(|value| decode_int(value, label))
                .collect(),
            _ => Err(GatError::ModelError(format!("{label} must be a list"))),
        }
    }

    #[test]
    fn theory_has_exact_coverage_equation() {
        let theory = time_tree_theory();
        assert_eq!(&*theory.name, "TimeTreeAllocation");
        for sort in [SPAN_LENGTH_SORT, WEIGHT_VECTOR_SORT, ALLOCATION_SORT] {
            assert!(theory.has_sort(sort));
        }
        for operation in [ALLOCATE_OP, TOTAL_OP] {
            assert!(theory.has_op(operation));
        }
        assert_eq!(theory.eqs.len(), 1);
        assert_eq!(&*theory.eqs[0].name, "exact_coverage");
    }

    #[test]
    fn finite_largest_remainder_carrier_passes_check_model() {
        let lengths: Vec<ModelValue> = (0_i64..=8).map(ModelValue::Int).collect();
        let weight_values = [
            vec![0_i64],
            vec![1],
            vec![1, 1],
            vec![1, 2],
            vec![0, 3, 1],
            vec![5, 2, 7, 3],
        ];
        let weights: Vec<ModelValue> = weight_values
            .iter()
            .map(|values| ModelValue::List(values.iter().copied().map(ModelValue::Int).collect()))
            .collect();
        let mut allocations = Vec::new();
        for length in 0_i64..=8 {
            for values in &weight_values {
                let weights_u32: Vec<u32> = values
                    .iter()
                    .map(|value| u32::try_from(*value).unwrap())
                    .collect();
                allocations.push(ModelValue::List(
                    allocate_weighted_spans(TickRange::new(0, length), &weights_u32)
                        .into_iter()
                        .map(|span| ModelValue::Int(span.length()))
                        .collect(),
                ));
            }
        }

        let mut model = Model::new("finite TimeTree largest-remainder allocation");
        model.add_sort(SPAN_LENGTH_SORT, lengths);
        model.add_sort(WEIGHT_VECTOR_SORT, weights);
        model.add_sort(ALLOCATION_SORT, allocations);
        model.add_op(ALLOCATE_OP, |args| {
            let length = decode_int(
                args.first()
                    .ok_or_else(|| GatError::ModelError("allocate missing length".into()))?,
                "length",
            )?;
            let raw_weights = decode_list(
                args.get(1)
                    .ok_or_else(|| GatError::ModelError("allocate missing weights".into()))?,
                "weights",
            )?;
            let weights: Vec<u32> = raw_weights
                .into_iter()
                .map(|value| {
                    u32::try_from(value)
                        .map_err(|_| GatError::ModelError("weight outside u32".into()))
                })
                .collect::<Result<_, _>>()?;
            Ok(ModelValue::List(
                allocate_weighted_spans(TickRange::new(0, length), &weights)
                    .into_iter()
                    .map(|span| ModelValue::Int(span.length()))
                    .collect(),
            ))
        });
        model.add_op(TOTAL_OP, |args| {
            let values = decode_list(
                args.first()
                    .ok_or_else(|| GatError::ModelError("total missing allocation".into()))?,
                "allocation",
            )?;
            Ok(ModelValue::Int(values.into_iter().sum()))
        });

        let violations = check_model(&model, &time_tree_theory())
            .expect("finite TimeTree allocation model evaluates");
        assert!(
            violations.is_empty(),
            "TimeTree allocation violations: {violations:?}"
        );
    }
}
