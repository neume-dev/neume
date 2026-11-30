//! Equational theory of sparse schedule deltas acting on schedules.

use panproto_gat::{Equation, Operation, Sort, SortExpr, Term, Theory};

/// Schedule carrier sort.
pub const SCHEDULE: &str = "Schedule";
/// Delta carrier sort.
pub const DELTA: &str = "Delta";
/// Difference operation.
pub const DIFF: &str = "diff";
/// Delta action.
pub const APPLY: &str = "apply";
/// Inverse operation.
pub const INVERT: &str = "invert";
/// Sequential composition operation.
pub const COMPOSE: &str = "compose";

/// Build the schedule-delta action theory.
#[must_use]
pub fn theory() -> Theory {
    let schedule = SortExpr::app(SCHEDULE, Vec::new());
    let delta = SortExpr::app(DELTA, Vec::new());
    let operations = vec![
        Operation::new(
            DIFF,
            vec![
                ("old".into(), schedule.clone()),
                ("new".into(), schedule.clone()),
            ],
            delta.clone(),
        ),
        Operation::new(
            APPLY,
            vec![
                ("delta".into(), delta.clone()),
                ("schedule".into(), schedule.clone()),
            ],
            schedule.clone(),
        ),
        Operation::unary(INVERT, "delta", delta.clone(), delta.clone()),
        Operation::new(
            COMPOSE,
            vec![("early".into(), delta.clone()), ("late".into(), delta)],
            SortExpr::app(DELTA, Vec::new()),
        ),
    ];
    let var = Term::var;
    let diff = |old, new| Term::app(DIFF, vec![old, new]);
    let apply = |delta, schedule| Term::app(APPLY, vec![delta, schedule]);
    let invert = |delta| Term::app(INVERT, vec![delta]);
    let compose = |early, late| Term::app(COMPOSE, vec![early, late]);
    let equations = vec![
        Equation::new(
            "soundness",
            apply(diff(var("a"), var("b")), var("a")),
            var("b"),
        ),
        Equation::new(
            "identity",
            apply(diff(var("a"), var("a")), var("a")),
            var("a"),
        ),
        Equation::new(
            "inverse",
            apply(invert(diff(var("a"), var("b"))), var("b")),
            var("a"),
        ),
        Equation::new(
            "composition",
            apply(
                compose(diff(var("a"), var("b")), diff(var("b"), var("c"))),
                var("a"),
            ),
            var("c"),
        ),
    ];
    Theory::new(
        "ScheduleDelta",
        vec![Sort::simple(SCHEDULE), Sort::simple(DELTA)],
        operations,
        equations,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use panproto_gat::{GatError, Model, ModelValue, check_model};

    #[test]
    fn schedule_delta_theory_has_expected_shape() {
        let theory = theory();
        assert_eq!(&*theory.name, "ScheduleDelta");
        for sort in [SCHEDULE, DELTA] {
            assert!(theory.has_sort(sort));
        }
        for operation in [DIFF, APPLY, INVERT, COMPOSE] {
            assert!(theory.has_op(operation));
        }
        assert_eq!(theory.eqs.len(), 4);
    }

    fn endpoints(value: &ModelValue) -> Result<(bool, bool), GatError> {
        match value {
            ModelValue::List(values) if values.len() == 2 => {
                match (values.first(), values.get(1)) {
                    (Some(ModelValue::Bool(old)), Some(ModelValue::Bool(new))) => Ok((*old, *new)),
                    _ => Err(GatError::ModelError(
                        "delta endpoints must be booleans".to_owned(),
                    )),
                }
            }
            _ => Err(GatError::ModelError(
                "delta must be a two-element list".to_owned(),
            )),
        }
    }

    #[test]
    fn finite_schedule_delta_groupoid_passes_check_model() {
        let schedules = vec![ModelValue::Bool(false), ModelValue::Bool(true)];
        let deltas = [false, true]
            .into_iter()
            .flat_map(|old| {
                [false, true].into_iter().map(move |new| {
                    ModelValue::List(vec![ModelValue::Bool(old), ModelValue::Bool(new)])
                })
            })
            .collect();
        let mut model = Model::new("two finite schedules");
        model.add_sort(SCHEDULE, schedules);
        model.add_sort(DELTA, deltas);
        model.add_op(DIFF, |args| {
            Ok(ModelValue::List(vec![
                args.first()
                    .cloned()
                    .ok_or_else(|| GatError::ModelError("diff missing old".to_owned()))?,
                args.get(1)
                    .cloned()
                    .ok_or_else(|| GatError::ModelError("diff missing new".to_owned()))?,
            ]))
        });
        model.add_op(APPLY, |args| {
            let (_, new) = endpoints(
                args.first()
                    .ok_or_else(|| GatError::ModelError("apply missing delta".to_owned()))?,
            )?;
            Ok(ModelValue::Bool(new))
        });
        model.add_op(INVERT, |args| {
            let (old, new) = endpoints(
                args.first()
                    .ok_or_else(|| GatError::ModelError("invert missing delta".to_owned()))?,
            )?;
            Ok(ModelValue::List(vec![
                ModelValue::Bool(new),
                ModelValue::Bool(old),
            ]))
        });
        model.add_op(COMPOSE, |args| {
            let (old, _) = endpoints(
                args.first()
                    .ok_or_else(|| GatError::ModelError("compose missing early".to_owned()))?,
            )?;
            let (_, new) = endpoints(
                args.get(1)
                    .ok_or_else(|| GatError::ModelError("compose missing late".to_owned()))?,
            )?;
            Ok(ModelValue::List(vec![
                ModelValue::Bool(old),
                ModelValue::Bool(new),
            ]))
        });

        let violations = check_model(&model, &theory()).expect("finite groupoid evaluates");
        assert!(
            violations.is_empty(),
            "schedule-delta violations: {violations:?}"
        );
    }
}
