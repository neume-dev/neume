//! The theory of event decorations: a free monoid on articulations.
//!
//! Sorts: `Decoration`, `Gesture`.
//! Operations: the two monoid structures and
//! `realize : Decoration -> Gesture`.
//! Equations: both sets of monoid laws plus preservation of identity and
//! append by realization.
//!
//! The carrier is [`neume_core::EventDecoration`]; `append` is
//! [`neume_core::EventDecoration::append`]. The "notation hint" field
//! is right-biased (last write wins), so the resulting algebra is a
//! monoid in the `Vec<Articulation> × Last<NotationHint>` product:  //! both components are monoids, hence so is the product.
//! both components are monoids, hence so is the product.

use panproto_gat::{Equation, Operation, Sort, SortExpr, Term, Theory};

/// Sort name for the decoration carrier.
pub const DECORATION: &str = "Decoration";

/// Sort name for the realized gesture carrier.
pub const GESTURE: &str = "Gesture";

/// Operation name for the identity decoration.
pub const EMPTY_OP: &str = "empty";

/// Operation name for the append (free-monoid binary op).
pub const APPEND_OP: &str = "append";

/// Operation name for the identity gesture.
pub const GESTURE_EMPTY_OP: &str = "gesture_empty";

/// Operation name for gesture merge.
pub const GESTURE_MERGE_OP: &str = "gesture_merge";

/// Operation name for ornament realization.
pub const REALIZE_OP: &str = "realize";

/// Build the canonical EventDecoration theory.
#[must_use]
pub fn theory() -> Theory {
    let decoration = SortExpr::app(DECORATION, Vec::new());
    let gesture = SortExpr::app(GESTURE, Vec::new());
    let sorts = vec![Sort::simple(DECORATION), Sort::simple(GESTURE)];
    let ops = vec![
        Operation::nullary(EMPTY_OP, decoration.clone()),
        Operation::new(
            APPEND_OP,
            vec![
                ("a".into(), decoration.clone()),
                ("b".into(), decoration.clone()),
            ],
            decoration.clone(),
        ),
        Operation::nullary(GESTURE_EMPTY_OP, gesture.clone()),
        Operation::new(
            GESTURE_MERGE_OP,
            vec![("a".into(), gesture.clone()), ("b".into(), gesture.clone())],
            gesture.clone(),
        ),
        Operation::new(REALIZE_OP, vec![("decoration".into(), decoration)], gesture),
    ];

    let empty = || Term::app(EMPTY_OP, vec![]);
    let app = |a: Term, b: Term| Term::app(APPEND_OP, vec![a, b]);
    let gesture_empty = || Term::app(GESTURE_EMPTY_OP, vec![]);
    let merge = |a: Term, b: Term| Term::app(GESTURE_MERGE_OP, vec![a, b]);
    let realize = |decoration: Term| Term::app(REALIZE_OP, vec![decoration]);
    let x = || Term::var("x");
    let y = || Term::var("y");
    let z = || Term::var("z");

    let eqs = vec![
        Equation::new("left_identity", app(empty(), x()), x()),
        Equation::new("right_identity", app(x(), empty()), x()),
        Equation::new(
            "associativity",
            app(app(x(), y()), z()),
            app(x(), app(y(), z())),
        ),
        Equation::new("realize_identity", realize(empty()), gesture_empty()),
        Equation::new(
            "realize_append",
            realize(app(x(), y())),
            merge(realize(x()), realize(y())),
        ),
    ];

    Theory::new("EventDecoration", sorts, ops, eqs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use panproto_gat::{Model, ModelValue, check_model};

    #[test]
    fn articulation_theory_has_expected_shape() {
        let th = theory();
        assert_eq!(&*th.name, "EventDecoration");
        assert!(th.has_sort(DECORATION));
        assert!(th.has_sort(GESTURE));
        for operation in [
            EMPTY_OP,
            APPEND_OP,
            GESTURE_EMPTY_OP,
            GESTURE_MERGE_OP,
            REALIZE_OP,
        ] {
            assert!(th.has_op(operation), "missing operation: {operation}");
        }
        let names: Vec<&str> = th.eqs.iter().map(|e| e.name.as_ref()).collect();
        for ax in [
            "left_identity",
            "right_identity",
            "associativity",
            "realize_identity",
            "realize_append",
        ] {
            assert!(names.contains(&ax), "missing axiom: {ax}");
        }
    }

    #[test]
    fn finite_ornament_realization_passes_check_model() {
        // Parity is a finite quotient of the free decoration and gesture
        // monoids. Identity realization preserves both operations and
        // therefore certifies the homomorphism equation on the full quotient.
        let carrier = vec![ModelValue::Int(0), ModelValue::Int(1)];
        let mut model = Model::new("finite ornament realization");
        model.add_sort(DECORATION, carrier.clone());
        model.add_sort(GESTURE, carrier);
        model.add_op(EMPTY_OP, |_| Ok(ModelValue::Int(0)));
        model.add_op(GESTURE_EMPTY_OP, |_| Ok(ModelValue::Int(0)));
        model.add_op(APPEND_OP, |args| parity_sum(args));
        model.add_op(GESTURE_MERGE_OP, |args| parity_sum(args));
        model.add_op(REALIZE_OP, |args| {
            args.first().cloned().ok_or_else(|| {
                panproto_gat::GatError::ModelError("realize needs one argument".to_owned())
            })
        });

        let violations = check_model(&model, &theory()).expect("finite model evaluates");
        assert!(
            violations.is_empty(),
            "ornament homomorphism violations: {violations:?}"
        );
    }

    fn parity_sum(args: &[ModelValue]) -> Result<ModelValue, panproto_gat::GatError> {
        match (args.first(), args.get(1)) {
            (Some(ModelValue::Int(left)), Some(ModelValue::Int(right))) => {
                Ok(ModelValue::Int((left + right).rem_euclid(2)))
            }
            _ => Err(panproto_gat::GatError::ModelError(
                "parity merge needs two integers".to_owned(),
            )),
        }
    }
}
