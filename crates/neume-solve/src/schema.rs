//! Constraint schemas as executable propagator metadata and GAT theories.

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use panproto_gat::{
    CheckModelOptions, Equation, EquationViolation, GatError, Model, ModelValue, Operation, Sort,
    SortExpr, Term, Theory, check_model_with_options, typecheck_theory,
};

/// Stable registry key for a rule schema.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RuleId(pub String);

impl RuleId {
    /// Construct an identifier.
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }
}

impl fmt::Display for RuleId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Runtime family implemented by a schema.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PropagatorKind {
    /// Harmonic-context membership.
    InDomainAtTick,
    /// Pairwise-distinct values.
    AllDifferent,
    /// Bounded interval relation.
    LinearInterval,
    /// Extensional n-ary relation.
    TableWindow,
    /// Degree-table lookup.
    Element,
}

/// A constraint's identity, algebraic theory, and executable family.
#[derive(Clone, Debug)]
pub struct ConstraintSchema {
    /// Stable identifier.
    pub id: RuleId,
    /// Predicate theory `holds(args) = true()`.
    pub theory: Theory,
    /// Runtime propagation family.
    pub propagator: PropagatorKind,
    /// Predicate arity.
    pub arity: usize,
}

impl ConstraintSchema {
    /// Build and typecheck the generic predicate theory.
    ///
    /// # Errors
    ///
    /// Returns a typechecking error if panproto rejects the generated theory.
    pub fn predicate(
        id: impl Into<String>,
        propagator: PropagatorKind,
        arity: usize,
    ) -> Result<Self, SchemaError> {
        let id = RuleId::new(id);
        let value = SortExpr::app("Value", Vec::new());
        let boolean = SortExpr::app("Bool", Vec::new());
        let inputs = (0..arity)
            .map(|index| (Arc::from(format!("x{index}")), value.clone()))
            .collect::<Vec<_>>();
        let args = (0..arity)
            .map(|index| Term::var(format!("x{index}")))
            .collect::<Vec<_>>();
        let theory = Theory::new(
            format!("Constraint.{}", id.0),
            vec![Sort::simple("Value"), Sort::simple("Bool")],
            vec![
                Operation::nullary("true", boolean.clone()),
                Operation::new("holds", inputs, boolean),
            ],
            vec![Equation::new(
                format!("{}.holds", id.0),
                Term::app("holds", args),
                Term::constant("true"),
            )],
        );
        typecheck_theory(&theory).map_err(|error| SchemaError::Panproto(error.to_string()))?;
        Ok(Self {
            id,
            theory,
            propagator,
            arity,
        })
    }

    pub(crate) fn certify_ground(
        &self,
        values: &[u16],
        satisfied: bool,
    ) -> Result<Vec<EquationViolation>, GatError> {
        let value_sort = SortExpr::app("Value", Vec::new());
        let bool_sort = SortExpr::app("Bool", Vec::new());
        let mut operations = vec![
            Operation::nullary("true", bool_sort.clone()),
            Operation::new(
                "holds",
                (0..values.len())
                    .map(|index| (Arc::from(format!("x{index}")), value_sort.clone()))
                    .collect(),
                bool_sort,
            ),
        ];
        operations.extend(
            (0..values.len())
                .map(|index| Operation::nullary(format!("slot_{index}"), value_sort.clone())),
        );
        let theory = Theory::new(
            format!("Ground.{}", self.id.0),
            vec![Sort::simple("Value"), Sort::simple("Bool")],
            operations,
            vec![Equation::new(
                format!("{}.ground", self.id.0),
                Term::app(
                    "holds",
                    (0..values.len())
                        .map(|index| Term::constant(format!("slot_{index}")))
                        .collect(),
                ),
                Term::constant("true"),
            )],
        );

        let mut model = Model::new(theory.name.to_string());
        let mut carrier = values
            .iter()
            .map(|value| ModelValue::Int(i64::from(*value)))
            .collect::<Vec<_>>();
        carrier.sort_by_key(|value| match value {
            ModelValue::Int(value) => *value,
            _ => 0,
        });
        carrier.dedup();
        if carrier.is_empty() {
            carrier.push(ModelValue::Null);
        }
        model.add_sort("Value", carrier);
        model.add_sort(
            "Bool",
            vec![ModelValue::Bool(false), ModelValue::Bool(true)],
        );
        model.add_op("true", |_| Ok(ModelValue::Bool(true)));
        model.add_op("holds", move |_| Ok(ModelValue::Bool(satisfied)));
        for (index, value) in values.iter().copied().enumerate() {
            model.add_op(format!("slot_{index}"), move |_| {
                Ok(ModelValue::Int(i64::from(value)))
            });
        }
        check_model_with_options(&model, &theory, &CheckModelOptions { max_assignments: 0 })
    }
}

/// Schema construction or registry failure.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
pub enum SchemaError {
    /// Generated GAT theory failed typechecking.
    #[error("panproto rejected constraint theory: {0}")]
    Panproto(String),
    /// Duplicate stable identifier.
    #[error("constraint schema `{0}` is already registered")]
    Duplicate(RuleId),
}

/// Shared schema registry, mirroring the transform registry's identifier dispatch.
#[derive(Clone, Debug, Default)]
pub struct ConstraintRegistry {
    schemas: HashMap<RuleId, Arc<ConstraintSchema>>,
}

impl ConstraintRegistry {
    /// Empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a schema.
    ///
    /// # Errors
    ///
    /// Rejects duplicate identifiers.
    pub fn insert(
        &mut self,
        schema: ConstraintSchema,
    ) -> Result<Arc<ConstraintSchema>, SchemaError> {
        if self.schemas.contains_key(&schema.id) {
            return Err(SchemaError::Duplicate(schema.id));
        }
        let schema = Arc::new(schema);
        self.schemas.insert(schema.id.clone(), Arc::clone(&schema));
        Ok(schema)
    }

    /// Resolve a schema.
    #[must_use]
    pub fn get(&self, id: &RuleId) -> Option<Arc<ConstraintSchema>> {
        self.schemas.get(id).cloned()
    }

    /// Number of registered schemas.
    #[must_use]
    pub fn len(&self) -> usize {
        self.schemas.len()
    }

    /// Whether no schemas are registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.schemas.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn predicate_theory_has_typed_bool_law() {
        let schema =
            ConstraintSchema::predicate("all_different.3", PropagatorKind::AllDifferent, 3)
                .unwrap();
        assert!(schema.theory.has_sort("Bool"));
        assert!(schema.theory.has_op("holds"));
        assert_eq!(schema.theory.eqs.len(), 1);
        assert!(schema.certify_ground(&[0, 1, 2], true).unwrap().is_empty());
        assert_eq!(schema.certify_ground(&[0, 0, 2], false).unwrap().len(), 1);
    }

    #[test]
    fn registry_rejects_duplicate_ids() {
        let schema = ConstraintSchema::predicate("element.2", PropagatorKind::Element, 2).unwrap();
        let mut registry = ConstraintRegistry::new();
        registry.insert(schema.clone()).unwrap();
        assert!(matches!(
            registry.insert(schema),
            Err(SchemaError::Duplicate(_))
        ));
    }
}
