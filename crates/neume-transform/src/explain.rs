//! Concise and expanded explanations for evaluated and persisted transforms.

use std::collections::BTreeMap;

use neume_structure::EntityId;

use crate::{
    EvaluatedTransform, TransformEvaluation, TransformExpression, TransformStepKind, TransformTerm,
    TransformTraceStep, TransformValue,
};

/// Requested explanation detail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransformExplanationDetail {
    /// One line per executed operation.
    Concise,
    /// Include signatures, effects, resources, identity, and evidence fields.
    Expanded,
}

/// Explanation of one evaluated result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransformExplanation {
    /// Zero-based result index.
    pub output_index: usize,
    /// Total interpreter work charged for the complete evaluation.
    pub visited_steps: u64,
    /// Short result summary.
    pub summary: String,
    /// Ordered explanation lines.
    pub lines: Vec<String>,
}

/// Persisted transform explanation for one output entity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntityTransformExplanation {
    /// Explained concrete/output entity.
    pub entity_id: EntityId,
    /// Every persisted step that records the entity as an output.
    pub steps: Vec<TransformExplanation>,
}

/// Explanation lookup or indexing diagnostic.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TransformExplanationError {
    /// Evaluated output index was absent.
    #[error("transform evaluation has no output {index}")]
    MissingOutput {
        /// Missing output index.
        index: usize,
    },
    /// Persisted trace identity repeated.
    #[error("transform trace step {id} is duplicated")]
    DuplicateTraceStep {
        /// Repeated step identity.
        id: neume_structure::TransformStepId,
    },
    /// No persisted step produced the entity.
    #[error("no transform trace produces entity {entity_id}")]
    UnknownOutputEntity {
        /// Missing entity.
        entity_id: EntityId,
    },
}

/// Explain one retained output of a runtime evaluation.
pub fn explain_evaluation_output<V>(
    evaluation: &TransformEvaluation<V>,
    output_index: usize,
    detail: TransformExplanationDetail,
) -> Result<TransformExplanation, TransformExplanationError> {
    let output =
        evaluation
            .outputs()
            .get(output_index)
            .ok_or(TransformExplanationError::MissingOutput {
                index: output_index,
            })?;
    Ok(explain_evaluated(
        output,
        output_index,
        evaluation.visited_steps(),
        detail,
    ))
}

fn explain_evaluated<V>(
    output: &EvaluatedTransform<V>,
    output_index: usize,
    visited_steps: u64,
    detail: TransformExplanationDetail,
) -> TransformExplanation {
    let shape = match output.datum().value() {
        TransformValue::Atom(_) => "atomic",
        TransformValue::Tensor(branches) => {
            return TransformExplanation {
                output_index,
                visited_steps,
                summary: format!(
                    "output {output_index}: tensor with {} branches after {} recorded operations",
                    branches.len(),
                    output.steps().len()
                ),
                lines: output
                    .steps()
                    .iter()
                    .enumerate()
                    .map(|(index, step)| explain_runtime_step(index, step, detail))
                    .collect(),
            };
        }
    };
    TransformExplanation {
        output_index,
        visited_steps,
        summary: format!(
            "output {output_index}: {shape} value after {} recorded operations",
            output.steps().len()
        ),
        lines: output
            .steps()
            .iter()
            .enumerate()
            .map(|(index, step)| explain_runtime_step(index, step, detail))
            .collect(),
    }
}

fn explain_runtime_step(
    index: usize,
    step: &crate::TransformExecutionStep,
    detail: TransformExplanationDetail,
) -> String {
    let kind = match step.kind() {
        TransformStepKind::Primitive(name) => format!("primitive {}", name.as_str()),
        TransformStepKind::Focus(name) => format!("focus {}", name.as_str()),
        TransformStepKind::Substitution(entity) => format!("substitute entity {entity}"),
        TransformStepKind::Iteration(name) => format!("iterate under {}", name.as_str()),
    };
    if detail == TransformExplanationDetail::Concise {
        return format!("{}. {kind}", index + 1);
    }
    let classes = step
        .profile()
        .iter()
        .map(|class| format!("{class:?}"))
        .collect::<Vec<_>>()
        .join("+");
    let score = step
        .score()
        .map_or_else(|| "none".to_owned(), |score| format!("{score:?}"));
    let seed = step.stochastic().map_or_else(
        || "none".to_owned(),
        |binding| {
            format!(
                "{}:{:?}",
                binding.seed_path().root_seed(),
                binding.seed_path().labels()
            )
        },
    );
    let evidence = evidence_keys(step.evidence());
    format!(
        "{}. {kind}; classes={classes}; score={score}; seed={seed}; evidence={evidence}",
        index + 1
    )
}

/// Read-only index from output entity identity to persisted transform steps.
pub struct TransformTraceIndex<'a> {
    by_output: BTreeMap<EntityId, Vec<&'a TransformTraceStep>>,
}

impl<'a> TransformTraceIndex<'a> {
    /// Index a finite persisted trace carrier.
    pub fn new(traces: &'a [TransformTraceStep]) -> Result<Self, TransformExplanationError> {
        let mut by_id = BTreeMap::new();
        let mut by_output: BTreeMap<EntityId, Vec<&TransformTraceStep>> = BTreeMap::new();
        for trace in traces {
            if by_id.insert(trace.id(), trace).is_some() {
                return Err(TransformExplanationError::DuplicateTraceStep { id: trace.id() });
            }
            for output in trace.output_entities() {
                by_output.entry(*output).or_default().push(trace);
            }
        }
        for traces in by_output.values_mut() {
            traces.sort_by_key(|trace| trace.id());
        }
        Ok(Self { by_output })
    }

    /// Explain every persisted transform step producing `entity_id`.
    pub fn explain_entity(
        &self,
        entity_id: EntityId,
        detail: TransformExplanationDetail,
    ) -> Result<EntityTransformExplanation, TransformExplanationError> {
        let traces = self
            .by_output
            .get(&entity_id)
            .ok_or(TransformExplanationError::UnknownOutputEntity { entity_id })?;
        Ok(EntityTransformExplanation {
            entity_id,
            steps: traces
                .iter()
                .enumerate()
                .map(|(index, trace)| explain_persisted(trace, index, detail))
                .collect(),
        })
    }
}

fn explain_persisted(
    trace: &TransformTraceStep,
    output_index: usize,
    detail: TransformExplanationDetail,
) -> TransformExplanation {
    let term = concise_term(trace.term());
    let summary = format!(
        "{} produced {} output entities from {} inputs",
        term,
        trace.output_entities().len(),
        trace.input_entities().len()
    );
    let lines = if detail == TransformExplanationDetail::Concise {
        vec![format!(
            "{} via package {}@{}",
            summary,
            trace.package().key(),
            trace.package().version()
        )]
    } else {
        let mut lines = Vec::new();
        lines.push(format!("step id: {}", trace.id()));
        lines.push(format!("request id: {}", trace.request_id()));
        lines.push(format!("context id: {}", trace.context_id()));
        lines.push(format!(
            "package: {}@{}",
            trace.package().key(),
            trace.package().version()
        ));
        lines.push(format!("input entities: {:?}", trace.input_entities()));
        lines.push(format!("output entities: {:?}", trace.output_entities()));
        lines.push(format!(
            "signature: {:?} -> {:?}",
            trace.term().signature().source(),
            trace.term().signature().target()
        ));
        lines.push(format!(
            "effect profile: {:?}",
            trace
                .term()
                .signature()
                .profile()
                .iter()
                .collect::<Vec<_>>()
        ));
        lines.push(format!(
            "context requirements: {:?}",
            trace.term().signature().context_requirements()
        ));
        lines.push(format!("term: {}", expanded_term(trace.term(), 0)));
        lines.push(format!(
            "evidence fields: {}",
            evidence_keys(trace.evidence())
        ));
        lines
    };
    TransformExplanation {
        output_index,
        visited_steps: 1,
        summary,
        lines,
    }
}

fn concise_term(term: &TransformTerm) -> String {
    match term.expression() {
        TransformExpression::Identity => "identity".to_owned(),
        TransformExpression::Primitive { operation, .. } => operation.as_str().to_owned(),
        TransformExpression::Sequential(terms) => {
            format!("sequence of {} transforms", terms.len())
        }
        TransformExpression::Parallel(terms) => {
            format!("parallel composition of {} transforms", terms.len())
        }
        TransformExpression::Focus { focus, .. } => {
            format!("focus {}", focus.name().as_str())
        }
        TransformExpression::Substitution { target, .. } => {
            format!("substitution at {target}")
        }
        TransformExpression::Choice {
            alternatives,
            selected,
        } => format!("choice {} of {}", selected + 1, alternatives.len()),
        TransformExpression::Iteration { count, law, .. } => {
            format!("repeat {count} under {}", law.name().as_str())
        }
    }
}

fn expanded_term(term: &TransformTerm, depth: usize) -> String {
    let indent = "  ".repeat(depth);
    match term.expression() {
        TransformExpression::Sequential(terms) | TransformExpression::Parallel(terms) => {
            let separator = if matches!(term.expression(), TransformExpression::Sequential(_)) {
                " then "
            } else {
                " alongside "
            };
            terms
                .iter()
                .map(|term| expanded_term(term, depth + 1))
                .collect::<Vec<_>>()
                .join(separator)
        }
        TransformExpression::Focus { term: inner, .. }
        | TransformExpression::Iteration { term: inner, .. } => {
            format!(
                "{indent}{} [{}]",
                concise_term(term),
                expanded_term(inner, depth + 1)
            )
        }
        TransformExpression::Choice {
            alternatives,
            selected,
        } => format!(
            "{indent}{} [{}]",
            concise_term(term),
            expanded_term(&alternatives[*selected], depth + 1)
        ),
        _ => format!("{indent}{}", concise_term(term)),
    }
}

fn evidence_keys(payload: &neume_structure::ExtensionPayload) -> String {
    let keys = payload
        .iter()
        .map(|(key, _)| key.as_str())
        .collect::<Vec<_>>();
    if keys.is_empty() {
        "none".to_owned()
    } else {
        keys.join(",")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::CanonicalBytes;
    use neume_structure::{
        ContextId, ExtensionField, ExtensionKey, ExtensionPayload, ExtensionValue,
        ModelContextRequirements, ModelRef, PackageRef, RealizationId, TheoryRef,
    };

    fn term(operation: &str) -> TransformTerm {
        let theory = TheoryRef::new("test.explain.theory", "1").unwrap();
        let model = ModelRef::new(
            &theory,
            "test.explain.model",
            "1",
            ModelContextRequirements::new(),
        )
        .unwrap();
        let sort = crate::TransformSort::atom(crate::TransformSortRef::new(
            PackageRef::new("test.explain.package", "1").unwrap(),
            &model,
            crate::TransformSortName::new("value").unwrap(),
        ));
        TransformTerm::primitive(
            crate::TransformSignature::new(
                sort.clone(),
                sort,
                crate::TransformClass::TotalDeterministicPure,
            ),
            crate::TransformName::new(operation).unwrap(),
            ExtensionPayload::new(),
            None,
        )
        .unwrap()
    }

    fn trace(operation: &str, output: EntityId, evidence_value: u64) -> TransformTraceStep {
        TransformTraceStep::new(
            RealizationId::from_canonical_slice(b"request"),
            ContextId::from_canonical_slice(b"context"),
            term(operation),
            [EntityId::from_canonical_slice(b"input")],
            [output],
            PackageRef::new("test.explain.package", "1").unwrap(),
            ExtensionPayload::from_fields([ExtensionField::new(
                ExtensionKey::new("decision").unwrap(),
                ExtensionValue::Count(evidence_value),
            )])
            .unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn persisted_explanation_retains_context_identity_and_derivation_difference() {
        let output = EntityId::from_canonical_slice(b"output");
        let first = trace("test.first", output, 1);
        let second = trace("test.second", output, 2);
        assert_ne!(first.id(), second.id());
        let traces = [first, second];
        let index = TransformTraceIndex::new(&traces).unwrap();
        let explanation = index
            .explain_entity(output, TransformExplanationDetail::Expanded)
            .unwrap();
        assert_eq!(explanation.steps.len(), 2);
        assert!(
            explanation.steps[0]
                .lines
                .iter()
                .any(|line| line.starts_with("context id:"))
        );
        assert!(
            explanation
                .steps
                .iter()
                .flat_map(|step| &step.lines)
                .any(|line| line.contains("decision"))
        );
    }

    #[test]
    fn duplicate_trace_identity_and_unknown_entity_fail_explicitly() {
        let output = EntityId::from_canonical_slice(b"output");
        let trace = trace("test.same", output, 1);
        assert!(matches!(
            TransformTraceIndex::new(&[trace.clone(), trace]),
            Err(TransformExplanationError::DuplicateTraceStep { .. })
        ));
        let index = TransformTraceIndex::new(&[]).unwrap();
        assert_eq!(
            index
                .explain_entity(output, TransformExplanationDetail::Concise)
                .unwrap_err(),
            TransformExplanationError::UnknownOutputEntity { entity_id: output }
        );
    }

    #[test]
    fn trace_context_changes_tamper_evident_identity() {
        let output = EntityId::from_canonical_slice(b"output");
        let original = trace("test.context", output, 1);
        let changed = TransformTraceStep::new(
            original.request_id(),
            ContextId::from_parent(original.context_id(), &CanonicalBytes::new()),
            original.term().clone(),
            original.input_entities().iter().copied(),
            original.output_entities().iter().copied(),
            original.package().clone(),
            original.evidence().clone(),
        )
        .unwrap();
        assert_ne!(original.id(), changed.id());
    }
}
