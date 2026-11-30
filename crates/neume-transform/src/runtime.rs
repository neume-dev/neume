//! Executable registry and interpreter for typed transformation terms.
//!
//! Syntax remains an immutable free term. Runtime behavior is supplied by
//! registered primitives and, for focus/substitution, an explicit structural
//! host. This keeps package vocabulary open while making effect class,
//! context, seed, objective, interaction, continuous index, result bounds,
//! and derivation evidence mandatory at one shared boundary.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;
use std::sync::Arc;

use neume_cat::registration::{RegistryReadyModel, StableKey};
use neume_effect::{Effect, EffectFamily, Handler, HandlerError, Term};
use neume_structure::{EntityId, ExtensionPayload, ModelContextRequirements, MusicalContext};
use panproto_gat::ModelValue;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::{
    FocusRegistration, IterationDeclaration, StochasticBinding, TransformClass,
    TransformExpression, TransformName, TransformProfile, TransformSignature, TransformSort,
    TransformTerm,
};

const TYPED_EFFECT_KIND: &str = "evaluate_typed";

/// Runtime value shape paired with a [`TransformSort`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum TransformValue<V> {
    /// One host- or package-owned atomic value.
    Atom(V),
    /// Ordered tensor value. Each branch retains its own exact sort.
    Tensor(Vec<TransformDatum<V>>),
}

/// One runtime value with its exact structural sort.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransformDatum<V> {
    sort: TransformSort,
    value: TransformValue<V>,
}

impl<V> TransformDatum<V> {
    /// Construct an atomic runtime datum.
    #[must_use]
    pub const fn atom(sort: TransformSort, value: V) -> Self {
        Self {
            sort,
            value: TransformValue::Atom(value),
        }
    }

    /// Construct an ordered tensor after checking branch sorts.
    pub fn tensor(
        sort: TransformSort,
        branches: Vec<Self>,
    ) -> Result<Self, TransformEvaluationError> {
        let TransformSort::Tensor(expected) = &sort else {
            return Err(TransformEvaluationError::ExpectedTensorSort);
        };
        if expected.len() != branches.len()
            || expected
                .iter()
                .zip(&branches)
                .any(|(expected, branch)| expected != branch.sort())
        {
            return Err(TransformEvaluationError::TensorShapeMismatch);
        }
        Ok(Self {
            sort,
            value: TransformValue::Tensor(branches),
        })
    }

    /// Return the exact runtime sort.
    #[must_use]
    pub const fn sort(&self) -> &TransformSort {
        &self.sort
    }

    /// Return the runtime value.
    #[must_use]
    pub const fn value(&self) -> &TransformValue<V> {
        &self.value
    }

    /// Consume this datum into its runtime value.
    #[must_use]
    pub fn into_value(self) -> TransformValue<V> {
        self.value
    }
}

/// Pure/offline restrictions versus explicitly handled evaluation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransformExecutionMode {
    /// Reject operations that require live interaction.
    OfflinePure,
    /// Permit operations whose required input is explicitly supplied.
    Handled,
}

/// Explicit resources and finite budgets for one evaluation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TransformExecutionEnvironment {
    mode: TransformExecutionMode,
    musical_context: Option<MusicalContext>,
    objective: Option<ExtensionPayload>,
    interaction: Option<ExtensionPayload>,
    continuous_numerator: Option<i64>,
    continuous_denominator: Option<u64>,
    max_results: usize,
    max_steps: u64,
}

impl TransformExecutionEnvironment {
    /// Construct an offline-pure environment with explicit finite budgets.
    pub fn offline(max_results: usize, max_steps: u64) -> Result<Self, TransformEvaluationError> {
        Self::new(TransformExecutionMode::OfflinePure, max_results, max_steps)
    }

    /// Construct a handled environment with explicit finite budgets.
    pub fn handled(max_results: usize, max_steps: u64) -> Result<Self, TransformEvaluationError> {
        Self::new(TransformExecutionMode::Handled, max_results, max_steps)
    }

    fn new(
        mode: TransformExecutionMode,
        max_results: usize,
        max_steps: u64,
    ) -> Result<Self, TransformEvaluationError> {
        if max_results == 0 || max_steps == 0 {
            return Err(TransformEvaluationError::EmptyBudget);
        }
        Ok(Self {
            mode,
            musical_context: None,
            objective: None,
            interaction: None,
            continuous_numerator: None,
            continuous_denominator: None,
            max_results,
            max_steps,
        })
    }

    /// Attach the musical context used to check signature requirements.
    #[must_use]
    pub fn with_musical_context(mut self, context: MusicalContext) -> Self {
        self.musical_context = Some(context);
        self
    }

    /// Attach the explicit objective required by optimizing primitives.
    #[must_use]
    pub fn with_objective(mut self, objective: ExtensionPayload) -> Self {
        self.objective = Some(objective);
        self
    }

    /// Attach a handled interactive response.
    #[must_use]
    pub fn with_interaction(mut self, interaction: ExtensionPayload) -> Self {
        self.interaction = Some(interaction);
        self
    }

    /// Attach a reduced exact continuous index.
    pub fn with_continuous_index(
        mut self,
        numerator: i64,
        denominator: u64,
    ) -> Result<Self, TransformEvaluationError> {
        if denominator == 0 {
            return Err(TransformEvaluationError::ZeroContinuousDenominator);
        }
        let divisor = gcd(numerator.unsigned_abs(), denominator);
        self.continuous_numerator = Some(numerator / i64::try_from(divisor).unwrap_or(1));
        self.continuous_denominator = Some(denominator / divisor);
        Ok(self)
    }

    /// Evaluation mode.
    #[must_use]
    pub const fn mode(&self) -> TransformExecutionMode {
        self.mode
    }

    /// Optional musical context.
    #[must_use]
    pub const fn musical_context(&self) -> Option<&MusicalContext> {
        self.musical_context.as_ref()
    }

    /// Optional optimizing objective.
    #[must_use]
    pub const fn objective(&self) -> Option<&ExtensionPayload> {
        self.objective.as_ref()
    }

    /// Optional handled interactive response.
    #[must_use]
    pub const fn interaction(&self) -> Option<&ExtensionPayload> {
        self.interaction.as_ref()
    }

    /// Optional reduced continuous index.
    #[must_use]
    pub const fn continuous_index(&self) -> Option<(i64, u64)> {
        match (self.continuous_numerator, self.continuous_denominator) {
            (Some(numerator), Some(denominator)) => Some((numerator, denominator)),
            _ => None,
        }
    }

    /// Maximum number of retained results.
    #[must_use]
    pub const fn max_results(&self) -> usize {
        self.max_results
    }

    /// Maximum number of visited term/primitive steps.
    #[must_use]
    pub const fn max_steps(&self) -> u64 {
        self.max_steps
    }

    fn validate(&self) -> Result<(), TransformEvaluationError> {
        if self.max_results == 0 || self.max_steps == 0 {
            return Err(TransformEvaluationError::EmptyBudget);
        }
        if self.continuous_denominator == Some(0)
            || self.continuous_numerator.is_some() != self.continuous_denominator.is_some()
        {
            return Err(TransformEvaluationError::InvalidContinuousIndex);
        }
        Ok(())
    }
}

/// Context presented to a registered primitive.
pub struct PrimitiveEvaluationContext<'a> {
    /// Complete explicit environment.
    pub environment: &'a TransformExecutionEnvironment,
    /// Stochastic binding carried by this primitive term, when applicable.
    pub stochastic: Option<&'a StochasticBinding>,
}

/// One candidate returned by a primitive evaluator.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrimitiveAlternative<V> {
    /// Candidate value. The registry attaches the declared target sort.
    pub value: TransformValue<V>,
    /// Package/host evidence explaining this candidate.
    pub evidence: ExtensionPayload,
    /// Exact lexicographic score, required only for optimizing primitives.
    pub score: Option<Vec<i64>>,
    /// Stable deterministic tie key, required to be unique among siblings.
    pub tie_key: Vec<u8>,
}

impl<V> PrimitiveAlternative<V> {
    /// Construct an unscored candidate.
    #[must_use]
    pub fn value(value: TransformValue<V>, evidence: ExtensionPayload, tie_key: Vec<u8>) -> Self {
        Self {
            value,
            evidence,
            score: None,
            tie_key,
        }
    }

    /// Construct an optimizing candidate with an exact lexicographic score.
    #[must_use]
    pub fn scored(
        value: TransformValue<V>,
        evidence: ExtensionPayload,
        score: Vec<i64>,
        tie_key: Vec<u8>,
    ) -> Self {
        Self {
            value,
            evidence,
            score: Some(score),
            tie_key,
        }
    }
}

/// Stable declaration paired with an executable primitive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransformPrimitiveDeclaration {
    operation: TransformName,
    signature: TransformSignature,
    max_outputs: usize,
}

impl TransformPrimitiveDeclaration {
    /// Declare a primitive and its finite output bound.
    pub fn new(
        operation: TransformName,
        signature: TransformSignature,
        max_outputs: usize,
    ) -> Result<Self, TransformEvaluationError> {
        if max_outputs == 0 {
            return Err(TransformEvaluationError::ZeroPrimitiveBound {
                operation: operation.as_str().to_owned(),
            });
        }
        if signature.primitive_class().is_none() {
            return Err(TransformEvaluationError::PrimitiveProfileNotAtomic {
                operation: operation.as_str().to_owned(),
            });
        }
        Ok(Self {
            operation,
            signature,
            max_outputs,
        })
    }

    /// Stable operation name.
    #[must_use]
    pub const fn operation(&self) -> &TransformName {
        &self.operation
    }

    /// Exact typed signature.
    #[must_use]
    pub const fn signature(&self) -> &TransformSignature {
        &self.signature
    }

    /// Declared finite candidate bound.
    #[must_use]
    pub const fn max_outputs(&self) -> usize {
        self.max_outputs
    }
}

/// Package- or host-supplied executable primitive.
pub trait TransformPrimitive<V>: Send + Sync {
    /// Evaluate one primitive call.
    fn evaluate(
        &self,
        input: &TransformDatum<V>,
        arguments: &ExtensionPayload,
        context: PrimitiveEvaluationContext<'_>,
    ) -> Result<Vec<PrimitiveAlternative<V>>, String>;
}

impl<V, F> TransformPrimitive<V> for F
where
    F: Fn(
            &TransformDatum<V>,
            &ExtensionPayload,
            PrimitiveEvaluationContext<'_>,
        ) -> Result<Vec<PrimitiveAlternative<V>>, String>
        + Send
        + Sync,
{
    fn evaluate(
        &self,
        input: &TransformDatum<V>,
        arguments: &ExtensionPayload,
        context: PrimitiveEvaluationContext<'_>,
    ) -> Result<Vec<PrimitiveAlternative<V>>, String> {
        self(input, arguments, context)
    }
}

/// Host boundary for lawful focus and structural substitution.
///
/// Implementations should resolve focus registrations through
/// [`crate::FocusRegistry`] rather than duplicating optic semantics.
pub trait StructuralTransformHost<V>: Send + Sync {
    /// Split a whole value into the registered focus and complement.
    fn decompose(
        &self,
        registration: &FocusRegistration,
        whole: &TransformDatum<V>,
    ) -> Result<(TransformDatum<V>, TransformDatum<V>), String>;

    /// Rebuild the whole using the replacement focus and original complement.
    fn rebuild(
        &self,
        registration: &FocusRegistration,
        focus: TransformDatum<V>,
        complement: &TransformDatum<V>,
        target_sort: &TransformSort,
    ) -> Result<TransformDatum<V>, String>;

    /// Apply an identity-addressed structural substitution.
    fn substitute(
        &self,
        subject: &TransformDatum<V>,
        target: EntityId,
        replacement: &ExtensionPayload,
        target_sort: &TransformSort,
    ) -> Result<(TransformDatum<V>, ExtensionPayload), String>;
}

/// Kind of one evaluation/derivation step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum TransformStepKind {
    /// Registered primitive.
    Primitive(TransformName),
    /// Lawful registered focus.
    Focus(crate::FocusName),
    /// Identity-addressed structural substitution.
    Substitution(EntityId),
    /// Registered lawful finite iteration.
    Iteration(crate::IterationLawName),
}

/// One explicit step retained on an evaluated path.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransformExecutionStep {
    kind: TransformStepKind,
    profile: TransformProfile,
    evidence: ExtensionPayload,
    score: Option<Vec<i64>>,
    stochastic: Option<StochasticBinding>,
}

impl TransformExecutionStep {
    /// Step kind.
    #[must_use]
    pub const fn kind(&self) -> &TransformStepKind {
        &self.kind
    }

    /// Conservative effect profile.
    #[must_use]
    pub const fn profile(&self) -> &TransformProfile {
        &self.profile
    }

    /// Structural evidence.
    #[must_use]
    pub const fn evidence(&self) -> &ExtensionPayload {
        &self.evidence
    }

    /// Optional exact optimizing score.
    #[must_use]
    pub fn score(&self) -> Option<&[i64]> {
        self.score.as_deref()
    }

    /// Optional stochastic binding.
    #[must_use]
    pub const fn stochastic(&self) -> Option<&StochasticBinding> {
        self.stochastic.as_ref()
    }
}

/// One result and its complete transform path.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvaluatedTransform<V> {
    datum: TransformDatum<V>,
    steps: Vec<TransformExecutionStep>,
}

impl<V> EvaluatedTransform<V> {
    /// Result datum.
    #[must_use]
    pub const fn datum(&self) -> &TransformDatum<V> {
        &self.datum
    }

    /// Ordered primitive/focus/substitution/iteration path.
    #[must_use]
    pub fn steps(&self) -> &[TransformExecutionStep] {
        &self.steps
    }
}

/// Finite evaluated result set.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransformEvaluation<V> {
    outputs: Vec<EvaluatedTransform<V>>,
    visited_steps: u64,
}

impl<V> TransformEvaluation<V> {
    /// Retained outputs in deterministic order.
    #[must_use]
    pub fn outputs(&self) -> &[EvaluatedTransform<V>] {
        &self.outputs
    }

    /// Number of interpreter nodes/primitive calls charged to the work budget.
    #[must_use]
    pub const fn visited_steps(&self) -> u64 {
        self.visited_steps
    }
}

struct RegisteredPrimitive<V> {
    declaration: TransformPrimitiveDeclaration,
    evaluator: Arc<dyn TransformPrimitive<V>>,
}

/// Open executable registry for one host value universe.
pub struct TransformRegistry<V> {
    primitives: BTreeMap<TransformName, RegisteredPrimitive<V>>,
    certified_models: BTreeSet<StableKey>,
    iteration_laws: BTreeMap<crate::IterationLawName, IterationDeclaration>,
    structural_host: Option<Arc<dyn StructuralTransformHost<V>>>,
}

impl<V> Default for TransformRegistry<V> {
    fn default() -> Self {
        Self {
            primitives: BTreeMap::new(),
            certified_models: BTreeSet::new(),
            iteration_laws: BTreeMap::new(),
            structural_host: None,
        }
    }
}

impl<V> TransformRegistry<V>
where
    V: Clone + Send + Sync + 'static,
{
    /// Construct an empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a CAT-007-certified model accepted by signatures and laws.
    pub fn register_model(
        &mut self,
        model: &impl RegistryReadyModel,
    ) -> Result<(), TransformEvaluationError> {
        let key = model.certified_declaration().model_key.clone();
        if !self.certified_models.insert(key.clone()) {
            return Err(TransformEvaluationError::DuplicateCertifiedModel {
                model: key.as_str().to_owned(),
            });
        }
        Ok(())
    }

    /// Register an exact iteration-law declaration.
    pub fn register_iteration_law(
        &mut self,
        law: IterationDeclaration,
    ) -> Result<(), TransformEvaluationError> {
        require_certified_model(&self.certified_models, law.registry_model_key())?;
        if self.iteration_laws.contains_key(law.name()) {
            return Err(TransformEvaluationError::DuplicateIterationLaw {
                name: law.name().as_str().to_owned(),
            });
        }
        self.iteration_laws.insert(law.name().clone(), law);
        Ok(())
    }

    /// Install the host used for focus and substitution.
    pub fn set_structural_host(
        &mut self,
        host: Arc<dyn StructuralTransformHost<V>>,
    ) -> Result<(), TransformEvaluationError> {
        if self.structural_host.replace(host).is_some() {
            return Err(TransformEvaluationError::DuplicateStructuralHost);
        }
        Ok(())
    }

    /// Register one typed executable primitive.
    pub fn register(
        &mut self,
        declaration: TransformPrimitiveDeclaration,
        evaluator: Arc<dyn TransformPrimitive<V>>,
    ) -> Result<(), TransformEvaluationError> {
        if let Some(arrow) = declaration.signature().category_arrow() {
            require_certified_model(&self.certified_models, arrow.certified_model())?;
        }
        let name = declaration.operation().clone();
        if self
            .primitives
            .insert(
                name.clone(),
                RegisteredPrimitive {
                    declaration,
                    evaluator,
                },
            )
            .is_some()
        {
            return Err(TransformEvaluationError::DuplicatePrimitive {
                operation: name.as_str().to_owned(),
            });
        }
        Ok(())
    }

    /// Resolve a primitive declaration.
    pub fn declaration(
        &self,
        operation: &TransformName,
    ) -> Result<&TransformPrimitiveDeclaration, TransformEvaluationError> {
        self.primitives
            .get(operation)
            .map(|entry| &entry.declaration)
            .ok_or_else(|| TransformEvaluationError::UnknownPrimitive {
                operation: operation.as_str().to_owned(),
            })
    }

    /// Evaluate a complete typed free term under explicit finite budgets.
    pub fn evaluate(
        &self,
        term: &TransformTerm,
        input: TransformDatum<V>,
        environment: &TransformExecutionEnvironment,
    ) -> Result<TransformEvaluation<V>, TransformEvaluationError> {
        environment.validate()?;
        let mut visited_steps = 0;
        let outputs = self.evaluate_inner(term, input, environment, &mut visited_steps)?;
        Ok(TransformEvaluation {
            outputs,
            visited_steps,
        })
    }

    fn evaluate_inner(
        &self,
        term: &TransformTerm,
        input: TransformDatum<V>,
        environment: &TransformExecutionEnvironment,
        visited_steps: &mut u64,
    ) -> Result<Vec<EvaluatedTransform<V>>, TransformEvaluationError> {
        charge_step(visited_steps, environment.max_steps)?;
        if input.sort() != term.signature().source() {
            return Err(TransformEvaluationError::InputSortMismatch);
        }
        check_context(term.signature(), environment)?;

        match term.expression() {
            TransformExpression::Identity => Ok(vec![EvaluatedTransform {
                datum: TransformDatum {
                    sort: term.signature().target().clone(),
                    value: input.into_value(),
                },
                steps: Vec::new(),
            }]),
            TransformExpression::Primitive {
                operation,
                arguments,
                stochastic,
            } => self.evaluate_primitive(
                term.signature(),
                operation,
                arguments,
                stochastic.as_ref(),
                &input,
                environment,
                visited_steps,
            ),
            TransformExpression::Sequential(terms) => {
                let mut current = vec![EvaluatedTransform {
                    datum: input,
                    steps: Vec::new(),
                }];
                for child in terms {
                    let mut next = Vec::new();
                    for output in current {
                        let branch =
                            self.evaluate_inner(child, output.datum, environment, visited_steps)?;
                        for mut result in branch {
                            let mut steps = output.steps.clone();
                            steps.append(&mut result.steps);
                            result.steps = steps;
                            push_bounded(&mut next, result, environment.max_results)?;
                        }
                    }
                    current = next;
                    if current.is_empty() {
                        break;
                    }
                }
                for output in &mut current {
                    output.datum.sort = term.signature().target().clone();
                }
                Ok(current)
            }
            TransformExpression::Parallel(terms) => {
                self.evaluate_parallel(term, terms, input, environment, visited_steps)
            }
            TransformExpression::Focus { focus, term: inner } => {
                self.evaluate_focus(term, focus, inner, &input, environment, visited_steps)
            }
            TransformExpression::Substitution {
                target,
                replacement,
            } => self.evaluate_substitution(term, *target, replacement, &input),
            TransformExpression::Choice {
                alternatives,
                selected,
            } => self.evaluate_inner(&alternatives[*selected], input, environment, visited_steps),
            TransformExpression::Iteration {
                term: repeated,
                count,
                law,
            } => self.evaluate_iteration(
                term,
                repeated,
                *count,
                law,
                input,
                environment,
                visited_steps,
            ),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn evaluate_primitive(
        &self,
        signature: &TransformSignature,
        operation: &TransformName,
        arguments: &ExtensionPayload,
        stochastic: Option<&StochasticBinding>,
        input: &TransformDatum<V>,
        environment: &TransformExecutionEnvironment,
        visited_steps: &mut u64,
    ) -> Result<Vec<EvaluatedTransform<V>>, TransformEvaluationError> {
        let registered = self.primitives.get(operation).ok_or_else(|| {
            TransformEvaluationError::UnknownPrimitive {
                operation: operation.as_str().to_owned(),
            }
        })?;
        if registered.declaration.signature() != signature {
            return Err(TransformEvaluationError::PrimitiveSignatureMismatch {
                operation: operation.as_str().to_owned(),
            });
        }
        let class = signature.primitive_class().ok_or_else(|| {
            TransformEvaluationError::PrimitiveProfileNotAtomic {
                operation: operation.as_str().to_owned(),
            }
        })?;
        require_class_resources(class, stochastic, environment)?;
        charge_step(visited_steps, environment.max_steps)?;
        let mut alternatives = registered
            .evaluator
            .evaluate(
                input,
                arguments,
                PrimitiveEvaluationContext {
                    environment,
                    stochastic,
                },
            )
            .map_err(|reason| TransformEvaluationError::PrimitiveFailed {
                operation: operation.as_str().to_owned(),
                reason,
            })?;
        validate_primitive_outputs(
            operation,
            class,
            registered.declaration.max_outputs(),
            &alternatives,
        )?;
        alternatives.sort_by(|left, right| {
            left.score
                .cmp(&right.score)
                .then_with(|| left.tie_key.cmp(&right.tie_key))
        });
        if class == TransformClass::Optimizing {
            alternatives.truncate(1);
        }
        alternatives
            .into_iter()
            .map(|alternative| {
                Ok(EvaluatedTransform {
                    datum: TransformDatum {
                        sort: signature.target().clone(),
                        value: alternative.value,
                    },
                    steps: vec![TransformExecutionStep {
                        kind: TransformStepKind::Primitive(operation.clone()),
                        profile: signature.profile().clone(),
                        evidence: alternative.evidence,
                        score: alternative.score,
                        stochastic: stochastic.cloned(),
                    }],
                })
            })
            .collect()
    }

    fn evaluate_parallel(
        &self,
        term: &TransformTerm,
        terms: &[TransformTerm],
        input: TransformDatum<V>,
        environment: &TransformExecutionEnvironment,
        visited_steps: &mut u64,
    ) -> Result<Vec<EvaluatedTransform<V>>, TransformEvaluationError> {
        let TransformValue::Tensor(branches) = input.into_value() else {
            return Err(TransformEvaluationError::ExpectedTensorValue);
        };
        if branches.len() != terms.len() {
            return Err(TransformEvaluationError::TensorShapeMismatch);
        }
        let mut products: Vec<(Vec<TransformDatum<V>>, Vec<TransformExecutionStep>)> =
            vec![(Vec::new(), Vec::new())];
        for (child, branch) in terms.iter().zip(branches) {
            let outputs = self.evaluate_inner(child, branch, environment, visited_steps)?;
            let mut next = Vec::new();
            for (values, steps) in products {
                for output in &outputs {
                    let mut branch_values = values.clone();
                    branch_values.push(output.datum.clone());
                    let mut branch_steps = steps.clone();
                    branch_steps.extend(output.steps.clone());
                    push_bounded(
                        &mut next,
                        (branch_values, branch_steps),
                        environment.max_results,
                    )?;
                }
            }
            products = next;
        }
        products
            .into_iter()
            .map(|(branches, steps)| {
                Ok(EvaluatedTransform {
                    datum: TransformDatum::tensor(term.signature().target().clone(), branches)?,
                    steps,
                })
            })
            .collect()
    }

    #[allow(clippy::too_many_arguments)]
    fn evaluate_focus(
        &self,
        outer: &TransformTerm,
        registration: &FocusRegistration,
        inner: &TransformTerm,
        input: &TransformDatum<V>,
        environment: &TransformExecutionEnvironment,
        visited_steps: &mut u64,
    ) -> Result<Vec<EvaluatedTransform<V>>, TransformEvaluationError> {
        require_certified_model(&self.certified_models, registration.registry_model_key())?;
        let host = self
            .structural_host
            .as_ref()
            .ok_or(TransformEvaluationError::MissingStructuralHost)?;
        let (focused, complement) = host
            .decompose(registration, input)
            .map_err(TransformEvaluationError::StructuralHost)?;
        let outputs = self.evaluate_inner(inner, focused, environment, visited_steps)?;
        outputs
            .into_iter()
            .map(|mut output| {
                let datum = host
                    .rebuild(
                        registration,
                        output.datum,
                        &complement,
                        outer.signature().target(),
                    )
                    .map_err(TransformEvaluationError::StructuralHost)?;
                output.steps.push(TransformExecutionStep {
                    kind: TransformStepKind::Focus(registration.name().clone()),
                    profile: outer.signature().profile().clone(),
                    evidence: ExtensionPayload::new(),
                    score: None,
                    stochastic: None,
                });
                Ok(EvaluatedTransform {
                    datum,
                    steps: output.steps,
                })
            })
            .collect()
    }

    fn evaluate_substitution(
        &self,
        term: &TransformTerm,
        target: EntityId,
        replacement: &ExtensionPayload,
        input: &TransformDatum<V>,
    ) -> Result<Vec<EvaluatedTransform<V>>, TransformEvaluationError> {
        let host = self
            .structural_host
            .as_ref()
            .ok_or(TransformEvaluationError::MissingStructuralHost)?;
        let (datum, evidence) = host
            .substitute(input, target, replacement, term.signature().target())
            .map_err(TransformEvaluationError::StructuralHost)?;
        Ok(vec![EvaluatedTransform {
            datum,
            steps: vec![TransformExecutionStep {
                kind: TransformStepKind::Substitution(target),
                profile: term.signature().profile().clone(),
                evidence,
                score: None,
                stochastic: None,
            }],
        }])
    }

    #[allow(clippy::too_many_arguments)]
    fn evaluate_iteration(
        &self,
        outer: &TransformTerm,
        repeated: &TransformTerm,
        count: u64,
        law: &IterationDeclaration,
        input: TransformDatum<V>,
        environment: &TransformExecutionEnvironment,
        visited_steps: &mut u64,
    ) -> Result<Vec<EvaluatedTransform<V>>, TransformEvaluationError> {
        let registered = self.iteration_laws.get(law.name()).ok_or_else(|| {
            TransformEvaluationError::UnknownIterationLaw {
                name: law.name().as_str().to_owned(),
            }
        })?;
        if registered != law {
            return Err(TransformEvaluationError::IterationLawMismatch {
                name: law.name().as_str().to_owned(),
            });
        }
        let mut current = vec![EvaluatedTransform {
            datum: input,
            steps: Vec::new(),
        }];
        for _ in 0..count {
            let mut next = Vec::new();
            for output in current {
                let branches =
                    self.evaluate_inner(repeated, output.datum, environment, visited_steps)?;
                for mut branch in branches {
                    let mut steps = output.steps.clone();
                    steps.append(&mut branch.steps);
                    branch.steps = steps;
                    push_bounded(&mut next, branch, environment.max_results)?;
                }
            }
            current = next;
            if current.is_empty() {
                break;
            }
        }
        for output in &mut current {
            output.steps.push(TransformExecutionStep {
                kind: TransformStepKind::Iteration(law.name().clone()),
                profile: outer.signature().profile().clone(),
                evidence: ExtensionPayload::new(),
                score: None,
                stochastic: None,
            });
            output.datum.sort = outer.signature().target().clone();
        }
        Ok(current)
    }
}

/// Handler that interprets typed transform effects through a registry.
pub struct TransformEffectHandler<V> {
    registry: Arc<TransformRegistry<V>>,
}

impl<V> TransformEffectHandler<V> {
    /// Bind a registry to the existing free-effect handler interface.
    #[must_use]
    pub const fn new(registry: Arc<TransformRegistry<V>>) -> Self {
        Self { registry }
    }
}

impl<V> Handler for TransformEffectHandler<V>
where
    V: Clone + Debug + Send + Sync + Serialize + DeserializeOwned + 'static,
{
    fn handle(&mut self, effect: &Effect) -> Result<ModelValue, HandlerError> {
        if effect.family != EffectFamily::Transform || effect.kind != TYPED_EFFECT_KIND {
            return Err(HandlerError::unhandled(effect));
        }
        let ModelValue::Str(payload) = &effect.args else {
            return Err(HandlerError::failed(
                effect,
                "typed transform effect requires a JSON string payload",
            ));
        };
        let request: TransformEffectRequest<V> = serde_json::from_str(payload)
            .map_err(|error| HandlerError::failed(effect, error.to_string()))?;
        let result = self
            .registry
            .evaluate(&request.term, request.input, &request.environment)
            .map_err(|error| HandlerError::failed(effect, error.to_string()))?;
        let encoded = serde_json::to_string(&result)
            .map_err(|error| HandlerError::failed(effect, error.to_string()))?;
        Ok(ModelValue::Str(encoded))
    }
}

#[derive(Serialize, Deserialize)]
struct TransformEffectRequest<V> {
    term: TransformTerm,
    input: TransformDatum<V>,
    environment: TransformExecutionEnvironment,
}

/// Lift typed transform evaluation into the existing sequential free-effect
/// term. Run the returned term with [`TransformEffectHandler`] or a handler
/// chain containing it.
pub fn typed_transform_effect_term<V>(
    term: TransformTerm,
    input: TransformDatum<V>,
    environment: TransformExecutionEnvironment,
) -> Result<Term<Result<TransformEvaluation<V>, TransformEvaluationError>>, TransformEvaluationError>
where
    V: Clone + Debug + Send + Serialize + DeserializeOwned + 'static,
{
    environment.validate()?;
    let payload = serde_json::to_string(&TransformEffectRequest {
        term,
        input,
        environment,
    })
    .map_err(|error| TransformEvaluationError::EffectCodec(error.to_string()))?;
    Ok(Term::perform(
        Effect::new(
            EffectFamily::Transform,
            TYPED_EFFECT_KIND,
            ModelValue::Str(payload),
        ),
        |response| match response {
            ModelValue::Str(payload) => serde_json::from_str(&payload)
                .map_err(|error| TransformEvaluationError::EffectCodec(error.to_string())),
            _ => Err(TransformEvaluationError::EffectCodec(
                "typed transform handler returned a non-string payload".to_owned(),
            )),
        },
    ))
}

/// Registration, resource, bound, or evaluation failure.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TransformEvaluationError {
    /// A runtime datum did not match the term's source sort.
    #[error("runtime transform input does not match the term source sort")]
    InputSortMismatch,
    /// Tensor construction requires a tensor sort.
    #[error("tensor construction requires TransformSort::Tensor")]
    ExpectedTensorSort,
    /// Parallel evaluation requires a tensor runtime value.
    #[error("parallel transform requires a tensor runtime value")]
    ExpectedTensorValue,
    /// Tensor branch count or branch sorts differ.
    #[error("tensor runtime shape does not match its typed signature")]
    TensorShapeMismatch,
    /// Execution budgets must both be non-zero.
    #[error("transform result and step budgets must be non-zero")]
    EmptyBudget,
    /// Evaluation exceeded the explicit step budget.
    #[error("transform evaluation exceeded its {max_steps}-step budget")]
    StepBudgetExceeded {
        /// Declared budget.
        max_steps: u64,
    },
    /// Evaluation exceeded the explicit result budget.
    #[error("transform evaluation exceeded its {max_results}-result budget")]
    ResultBudgetExceeded {
        /// Declared budget.
        max_results: usize,
    },
    /// Continuous index denominator was zero.
    #[error("continuous transform index denominator must be non-zero")]
    ZeroContinuousDenominator,
    /// Serialized continuous index was incomplete or invalid.
    #[error("continuous transform index is structurally invalid")]
    InvalidContinuousIndex,
    /// A primitive declared no output capacity.
    #[error("primitive `{operation}` must declare a non-zero output bound")]
    ZeroPrimitiveBound {
        /// Primitive name.
        operation: String,
    },
    /// A primitive signature had a composite profile.
    #[error("primitive `{operation}` must declare exactly one evaluation class")]
    PrimitiveProfileNotAtomic {
        /// Primitive name.
        operation: String,
    },
    /// Primitive name was already registered.
    #[error("primitive `{operation}` is already registered")]
    DuplicatePrimitive {
        /// Primitive name.
        operation: String,
    },
    /// Primitive name is unknown.
    #[error("primitive `{operation}` is not registered")]
    UnknownPrimitive {
        /// Primitive name.
        operation: String,
    },
    /// Stored term signature differs from the registered declaration.
    #[error("primitive `{operation}` term signature differs from its registration")]
    PrimitiveSignatureMismatch {
        /// Primitive name.
        operation: String,
    },
    /// Primitive implementation failed.
    #[error("primitive `{operation}` failed: {reason}")]
    PrimitiveFailed {
        /// Primitive name.
        operation: String,
        /// Package/host diagnostic.
        reason: String,
    },
    /// Primitive returned more than its finite bound.
    #[error("primitive `{operation}` produced {actual} outputs, exceeding {bound}")]
    PrimitiveBoundExceeded {
        /// Primitive name.
        operation: String,
        /// Declared bound.
        bound: usize,
        /// Actual result count.
        actual: usize,
    },
    /// Primitive cardinality violated its class contract.
    #[error("primitive `{operation}` returned {actual} outputs, but {class:?} requires {expected}")]
    PrimitiveCardinality {
        /// Primitive name.
        operation: String,
        /// Evaluation class.
        class: TransformClass,
        /// Required cardinality.
        expected: &'static str,
        /// Actual result count.
        actual: usize,
    },
    /// Sibling alternatives reused a tie key.
    #[error("primitive `{operation}` returned duplicate deterministic tie keys")]
    DuplicateTieKey {
        /// Primitive name.
        operation: String,
    },
    /// Optimizing primitive lacked an objective.
    #[error("optimizing transform requires an explicit objective/policy")]
    MissingObjective,
    /// Optimizing output lacked an exact score.
    #[error("optimizing primitive `{operation}` returned an unscored output")]
    MissingOptimizationScore {
        /// Primitive name.
        operation: String,
    },
    /// Non-optimizing primitive returned an optimizing score.
    #[error("non-optimizing primitive `{operation}` returned an optimization score")]
    UnexpectedOptimizationScore {
        /// Primitive name.
        operation: String,
    },
    /// Stochastic primitive lacked a seed binding.
    #[error("stochastic transform requires an explicit seed binding")]
    MissingStochasticBinding,
    /// Interactive operation entered an offline-pure path.
    #[error("interactive transform cannot enter an offline-pure path")]
    InteractiveInOfflinePath,
    /// Interactive operation lacked explicit handled input.
    #[error("interactive transform requires an explicit handler response")]
    MissingInteraction,
    /// Continuous operation lacked an exact index.
    #[error("continuous transform requires an exact evaluation index")]
    MissingContinuousIndex,
    /// Required musical context was absent.
    #[error("transform signature requires an explicit musical context")]
    MissingMusicalContext,
    /// Musical context did not meet signature requirements.
    #[error("transform context check failed: {0}")]
    Context(String),
    /// Category/law/focus model was not certified in this runtime registry.
    #[error("certified model `{model}` is not registered")]
    UnknownCertifiedModel {
        /// Stable model key.
        model: String,
    },
    /// Certified model was registered twice.
    #[error("certified model `{model}` is already registered")]
    DuplicateCertifiedModel {
        /// Stable model key.
        model: String,
    },
    /// Iteration law was registered twice.
    #[error("iteration law `{name}` is already registered")]
    DuplicateIterationLaw {
        /// Law name.
        name: String,
    },
    /// Iteration law was not registered.
    #[error("iteration law `{name}` is not registered")]
    UnknownIterationLaw {
        /// Law name.
        name: String,
    },
    /// Term law metadata differs from runtime registration.
    #[error("iteration law `{name}` does not match its runtime registration")]
    IterationLawMismatch {
        /// Law name.
        name: String,
    },
    /// Structural host was installed twice.
    #[error("a structural transform host is already installed")]
    DuplicateStructuralHost,
    /// Focus/substitution had no structural host.
    #[error("focus and substitution require a structural transform host")]
    MissingStructuralHost,
    /// Structural host failed.
    #[error("structural transform host failed: {0}")]
    StructuralHost(String),
    /// JSON/ModelValue effect transport failed.
    #[error("typed transform effect codec failed: {0}")]
    EffectCodec(String),
}

fn check_context(
    signature: &TransformSignature,
    environment: &TransformExecutionEnvironment,
) -> Result<(), TransformEvaluationError> {
    if signature.context_requirements() == &ModelContextRequirements::new() {
        return Ok(());
    }
    let context = environment
        .musical_context()
        .ok_or(TransformEvaluationError::MissingMusicalContext)?;
    signature
        .check_context(context)
        .map_err(|error| TransformEvaluationError::Context(error.to_string()))
}

fn require_class_resources(
    class: TransformClass,
    stochastic: Option<&StochasticBinding>,
    environment: &TransformExecutionEnvironment,
) -> Result<(), TransformEvaluationError> {
    match class {
        TransformClass::Optimizing if environment.objective().is_none() => {
            Err(TransformEvaluationError::MissingObjective)
        }
        TransformClass::Stochastic if stochastic.is_none() => {
            Err(TransformEvaluationError::MissingStochasticBinding)
        }
        TransformClass::Interactive
            if environment.mode() == TransformExecutionMode::OfflinePure =>
        {
            Err(TransformEvaluationError::InteractiveInOfflinePath)
        }
        TransformClass::Interactive if environment.interaction().is_none() => {
            Err(TransformEvaluationError::MissingInteraction)
        }
        TransformClass::Continuous if environment.continuous_index().is_none() => {
            Err(TransformEvaluationError::MissingContinuousIndex)
        }
        _ => Ok(()),
    }
}

fn validate_primitive_outputs<V>(
    operation: &TransformName,
    class: TransformClass,
    bound: usize,
    alternatives: &[PrimitiveAlternative<V>],
) -> Result<(), TransformEvaluationError> {
    let actual = alternatives.len();
    if actual > bound {
        return Err(TransformEvaluationError::PrimitiveBoundExceeded {
            operation: operation.as_str().to_owned(),
            bound,
            actual,
        });
    }
    let expected = match class {
        TransformClass::Partial | TransformClass::Relational => None,
        TransformClass::TotalDeterministicPure
        | TransformClass::Stochastic
        | TransformClass::Interactive
        | TransformClass::Continuous => Some("exactly one output"),
        TransformClass::Optimizing => Some("at least one output"),
    };
    let invalid = match class {
        TransformClass::Partial => actual > 1,
        TransformClass::Relational => false,
        TransformClass::Optimizing => actual == 0,
        _ => actual != 1,
    };
    if invalid {
        return Err(TransformEvaluationError::PrimitiveCardinality {
            operation: operation.as_str().to_owned(),
            class,
            expected: expected.unwrap_or("zero or one output"),
            actual,
        });
    }
    let mut tie_keys = BTreeSet::new();
    if alternatives
        .iter()
        .any(|alternative| !tie_keys.insert(&alternative.tie_key))
    {
        return Err(TransformEvaluationError::DuplicateTieKey {
            operation: operation.as_str().to_owned(),
        });
    }
    for alternative in alternatives {
        match (class, alternative.score.is_some()) {
            (TransformClass::Optimizing, false) => {
                return Err(TransformEvaluationError::MissingOptimizationScore {
                    operation: operation.as_str().to_owned(),
                });
            }
            (TransformClass::Optimizing, true) | (_, false) => {}
            (_, true) => {
                return Err(TransformEvaluationError::UnexpectedOptimizationScore {
                    operation: operation.as_str().to_owned(),
                });
            }
        }
    }
    Ok(())
}

fn require_certified_model(
    models: &BTreeSet<StableKey>,
    model: &StableKey,
) -> Result<(), TransformEvaluationError> {
    if models.contains(model) {
        Ok(())
    } else {
        Err(TransformEvaluationError::UnknownCertifiedModel {
            model: model.as_str().to_owned(),
        })
    }
}

fn charge_step(visited: &mut u64, max_steps: u64) -> Result<(), TransformEvaluationError> {
    *visited = visited
        .checked_add(1)
        .ok_or(TransformEvaluationError::StepBudgetExceeded { max_steps })?;
    if *visited > max_steps {
        return Err(TransformEvaluationError::StepBudgetExceeded { max_steps });
    }
    Ok(())
}

fn push_bounded<T>(
    values: &mut Vec<T>,
    value: T,
    max_results: usize,
) -> Result<(), TransformEvaluationError> {
    if values.len() == max_results {
        return Err(TransformEvaluationError::ResultBudgetExceeded { max_results });
    }
    values.push(value);
    Ok(())
}

const fn gcd(mut left: u64, mut right: u64) -> u64 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    if left == 0 { 1 } else { left }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_effect::run;
    use neume_structure::{
        ExtensionField, ExtensionKey, ExtensionValue, ModelRef, PackageRef, TheoryRef,
    };

    fn sort(name: &str) -> TransformSort {
        let theory = TheoryRef::new("test.runtime.theory", "1").unwrap();
        let model = ModelRef::new(
            &theory,
            "test.runtime.model",
            "1",
            ModelContextRequirements::new(),
        )
        .unwrap();
        TransformSort::atom(crate::TransformSortRef::new(
            PackageRef::new("test.runtime.package", "1").unwrap(),
            &model,
            crate::TransformSortName::new(name).unwrap(),
        ))
    }

    fn signature(source: &str, target: &str, class: TransformClass) -> TransformSignature {
        TransformSignature::new(sort(source), sort(target), class)
    }

    fn primitive(
        signature: &TransformSignature,
        operation: &str,
        stochastic: Option<StochasticBinding>,
    ) -> TransformTerm {
        TransformTerm::primitive(
            signature.clone(),
            TransformName::new(operation).unwrap(),
            ExtensionPayload::new(),
            stochastic,
        )
        .unwrap()
    }

    fn atom(datum: &TransformDatum<i64>) -> i64 {
        let TransformValue::Atom(value) = datum.value() else {
            panic!("expected atomic test value");
        };
        *value
    }

    fn evidence(label: &str) -> ExtensionPayload {
        ExtensionPayload::from_fields([ExtensionField::new(
            ExtensionKey::new("label").unwrap(),
            ExtensionValue::Text(label.to_owned().try_into().unwrap()),
        )])
        .unwrap()
    }

    fn register_add(
        registry: &mut TransformRegistry<i64>,
        operation: &str,
        signature: TransformSignature,
        amount: i64,
    ) {
        let declaration = TransformPrimitiveDeclaration::new(
            TransformName::new(operation).unwrap(),
            signature,
            1,
        )
        .unwrap();
        registry
            .register(
                declaration,
                Arc::new(
                    move |input: &TransformDatum<i64>,
                          _arguments: &ExtensionPayload,
                          _context: PrimitiveEvaluationContext<'_>| {
                        Ok(vec![PrimitiveAlternative::value(
                            TransformValue::Atom(atom(input) + amount),
                            evidence("add"),
                            vec![0],
                        )])
                    },
                ),
            )
            .unwrap();
    }

    #[test]
    fn sequential_evaluation_is_typed_and_retains_every_step() {
        let mut registry = TransformRegistry::new();
        let first_signature = signature("source", "middle", TransformClass::TotalDeterministicPure);
        let second_signature =
            signature("middle", "target", TransformClass::TotalDeterministicPure);
        register_add(&mut registry, "test.add-two", first_signature.clone(), 2);
        register_add(&mut registry, "test.add-three", second_signature.clone(), 3);
        let term = TransformTerm::sequential(
            signature("source", "target", TransformClass::TotalDeterministicPure),
            vec![
                primitive(&first_signature, "test.add-two", None),
                primitive(&second_signature, "test.add-three", None),
            ],
        )
        .unwrap();

        let result = registry
            .evaluate(
                &term,
                TransformDatum::atom(sort("source"), 7),
                &TransformExecutionEnvironment::offline(4, 16).unwrap(),
            )
            .unwrap();

        assert_eq!(result.outputs().len(), 1);
        assert_eq!(atom(result.outputs()[0].datum()), 12);
        assert_eq!(result.outputs()[0].steps().len(), 2);
        assert_eq!(result.visited_steps(), 5);
    }

    #[test]
    fn relational_results_are_bounded_and_sorted_by_stable_tie_key() {
        let signature = signature("source", "target", TransformClass::Relational);
        let operation = TransformName::new("test.relation").unwrap();
        let mut registry = TransformRegistry::new();
        registry
            .register(
                TransformPrimitiveDeclaration::new(operation.clone(), signature.clone(), 3)
                    .unwrap(),
                Arc::new(
                    |_input: &TransformDatum<i64>,
                     _arguments: &ExtensionPayload,
                     _context: PrimitiveEvaluationContext<'_>| {
                        Ok(vec![
                            PrimitiveAlternative::value(
                                TransformValue::Atom(20),
                                evidence("later"),
                                vec![2],
                            ),
                            PrimitiveAlternative::value(
                                TransformValue::Atom(10),
                                evidence("earlier"),
                                vec![1],
                            ),
                        ])
                    },
                ),
            )
            .unwrap();
        let result = registry
            .evaluate(
                &primitive(&signature, operation.as_str(), None),
                TransformDatum::atom(sort("source"), 0),
                &TransformExecutionEnvironment::offline(2, 8).unwrap(),
            )
            .unwrap();
        assert_eq!(
            result
                .outputs()
                .iter()
                .map(|output| atom(output.datum()))
                .collect::<Vec<_>>(),
            [10, 20]
        );
    }

    #[test]
    fn primitive_bound_and_duplicate_tie_keys_fail_closed() {
        let signature = signature("source", "target", TransformClass::Relational);
        for (operation, bound, ties, expected) in [
            ("test.over-bound", 1, vec![vec![0], vec![1]], "exceeding"),
            ("test.duplicate-tie", 2, vec![vec![0], vec![0]], "duplicate"),
        ] {
            let mut registry = TransformRegistry::new();
            let operation = TransformName::new(operation).unwrap();
            registry
                .register(
                    TransformPrimitiveDeclaration::new(operation.clone(), signature.clone(), bound)
                        .unwrap(),
                    Arc::new(
                        move |_input: &TransformDatum<i64>,
                              _arguments: &ExtensionPayload,
                              _context: PrimitiveEvaluationContext<'_>| {
                            Ok(ties
                                .iter()
                                .enumerate()
                                .map(|(index, tie)| {
                                    PrimitiveAlternative::value(
                                        TransformValue::Atom(index as i64),
                                        ExtensionPayload::new(),
                                        tie.clone(),
                                    )
                                })
                                .collect())
                        },
                    ),
                )
                .unwrap();
            let error = registry
                .evaluate(
                    &primitive(&signature, operation.as_str(), None),
                    TransformDatum::atom(sort("source"), 0),
                    &TransformExecutionEnvironment::offline(4, 8).unwrap(),
                )
                .unwrap_err();
            assert!(error.to_string().contains(expected), "{error}");
        }
    }

    #[test]
    fn optimizing_is_impossible_without_policy_and_selects_exact_minimum() {
        let signature = signature("source", "target", TransformClass::Optimizing);
        let operation = TransformName::new("test.optimize").unwrap();
        let mut registry = TransformRegistry::new();
        registry
            .register(
                TransformPrimitiveDeclaration::new(operation.clone(), signature.clone(), 3)
                    .unwrap(),
                Arc::new(
                    |_input: &TransformDatum<i64>,
                     _arguments: &ExtensionPayload,
                     _context: PrimitiveEvaluationContext<'_>| {
                        Ok(vec![
                            PrimitiveAlternative::scored(
                                TransformValue::Atom(1),
                                evidence("expensive"),
                                vec![9],
                                vec![0],
                            ),
                            PrimitiveAlternative::scored(
                                TransformValue::Atom(2),
                                evidence("preferred"),
                                vec![2],
                                vec![1],
                            ),
                        ])
                    },
                ),
            )
            .unwrap();
        let term = primitive(&signature, operation.as_str(), None);
        assert_eq!(
            registry
                .evaluate(
                    &term,
                    TransformDatum::atom(sort("source"), 0),
                    &TransformExecutionEnvironment::offline(3, 8).unwrap(),
                )
                .unwrap_err(),
            TransformEvaluationError::MissingObjective
        );
        let result = registry
            .evaluate(
                &term,
                TransformDatum::atom(sort("source"), 0),
                &TransformExecutionEnvironment::offline(3, 8)
                    .unwrap()
                    .with_objective(evidence("minimum")),
            )
            .unwrap();
        assert_eq!(atom(result.outputs()[0].datum()), 2);
        assert_eq!(result.outputs()[0].steps()[0].score(), Some(&[2][..]));
    }

    #[test]
    fn partial_relational_stochastic_interactive_and_continuous_are_distinct() {
        let cases = [
            (TransformClass::Partial, "test.partial"),
            (TransformClass::Stochastic, "test.stochastic"),
            (TransformClass::Interactive, "test.interactive"),
            (TransformClass::Continuous, "test.continuous"),
        ];
        for (class, operation) in cases {
            let signature = signature("source", "target", class);
            let mut registry = TransformRegistry::new();
            registry
                .register(
                    TransformPrimitiveDeclaration::new(
                        TransformName::new(operation).unwrap(),
                        signature.clone(),
                        1,
                    )
                    .unwrap(),
                    Arc::new(
                        move |input: &TransformDatum<i64>,
                              _arguments: &ExtensionPayload,
                              context: PrimitiveEvaluationContext<'_>| {
                            if class == TransformClass::Partial && atom(input) < 0 {
                                return Ok(Vec::new());
                            }
                            if class == TransformClass::Stochastic {
                                assert!(context.stochastic.is_some());
                            }
                            Ok(vec![PrimitiveAlternative::value(
                                TransformValue::Atom(atom(input) + 1),
                                ExtensionPayload::new(),
                                vec![0],
                            )])
                        },
                    ),
                )
                .unwrap();
            let stochastic = (class == TransformClass::Stochastic)
                .then(|| StochasticBinding::new(neume_stoch::SeedPath::root(7)));
            let term = primitive(&signature, operation, stochastic);
            let base = TransformExecutionEnvironment::offline(2, 8).unwrap();
            let environment = match class {
                TransformClass::Interactive => TransformExecutionEnvironment::handled(2, 8)
                    .unwrap()
                    .with_interaction(evidence("answer")),
                TransformClass::Continuous => base.with_continuous_index(2, 4).unwrap(),
                _ => base,
            };
            let result = registry
                .evaluate(
                    &term,
                    TransformDatum::atom(
                        sort("source"),
                        if class == TransformClass::Partial {
                            -1
                        } else {
                            1
                        },
                    ),
                    &environment,
                )
                .unwrap();
            assert_eq!(
                result.outputs().is_empty(),
                class == TransformClass::Partial
            );
        }
    }

    #[test]
    fn interactive_and_continuous_resources_fail_before_callback_dispatch() {
        for (class, expected) in [
            (
                TransformClass::Interactive,
                TransformEvaluationError::InteractiveInOfflinePath,
            ),
            (
                TransformClass::Continuous,
                TransformEvaluationError::MissingContinuousIndex,
            ),
        ] {
            let signature = signature("source", "target", class);
            let operation = format!("test.{class:?}").to_lowercase();
            let mut registry = TransformRegistry::new();
            registry
                .register(
                    TransformPrimitiveDeclaration::new(
                        TransformName::new(&operation).unwrap(),
                        signature.clone(),
                        1,
                    )
                    .unwrap(),
                    Arc::new(
                        |_input: &TransformDatum<i64>,
                         _arguments: &ExtensionPayload,
                         _context: PrimitiveEvaluationContext<'_>| {
                            panic!("resource failure must precede evaluator dispatch")
                        },
                    ),
                )
                .unwrap();
            assert_eq!(
                registry
                    .evaluate(
                        &primitive(&signature, &operation, None),
                        TransformDatum::atom(sort("source"), 0),
                        &TransformExecutionEnvironment::offline(1, 4).unwrap(),
                    )
                    .unwrap_err(),
                expected
            );
        }
    }

    #[test]
    fn parallel_composition_forms_bounded_cartesian_products() {
        let relation = signature("source", "target", TransformClass::Relational);
        let mut registry = TransformRegistry::new();
        registry
            .register(
                TransformPrimitiveDeclaration::new(
                    TransformName::new("test.branch").unwrap(),
                    relation.clone(),
                    2,
                )
                .unwrap(),
                Arc::new(
                    |input: &TransformDatum<i64>,
                     _arguments: &ExtensionPayload,
                     _context: PrimitiveEvaluationContext<'_>| {
                        Ok(vec![
                            PrimitiveAlternative::value(
                                TransformValue::Atom(atom(input)),
                                ExtensionPayload::new(),
                                vec![0],
                            ),
                            PrimitiveAlternative::value(
                                TransformValue::Atom(atom(input) + 10),
                                ExtensionPayload::new(),
                                vec![1],
                            ),
                        ])
                    },
                ),
            )
            .unwrap();
        let term = TransformTerm::parallel(
            TransformSignature::new(
                TransformSort::Tensor(vec![sort("source"), sort("source")]),
                TransformSort::Tensor(vec![sort("target"), sort("target")]),
                TransformClass::Relational,
            ),
            vec![
                primitive(&relation, "test.branch", None),
                primitive(&relation, "test.branch", None),
            ],
        )
        .unwrap();
        let input = TransformDatum::tensor(
            TransformSort::Tensor(vec![sort("source"), sort("source")]),
            vec![
                TransformDatum::atom(sort("source"), 1),
                TransformDatum::atom(sort("source"), 2),
            ],
        )
        .unwrap();
        assert_eq!(
            registry
                .evaluate(
                    &term,
                    input.clone(),
                    &TransformExecutionEnvironment::offline(3, 16).unwrap(),
                )
                .unwrap_err(),
            TransformEvaluationError::ResultBudgetExceeded { max_results: 3 }
        );
        let result = registry
            .evaluate(
                &term,
                input,
                &TransformExecutionEnvironment::offline(4, 16).unwrap(),
            )
            .unwrap();
        assert_eq!(result.outputs().len(), 4);
    }

    #[test]
    fn typed_evaluation_runs_through_the_shared_free_effect_handler() {
        let signature = signature("source", "target", TransformClass::TotalDeterministicPure);
        let mut registry = TransformRegistry::new();
        register_add(&mut registry, "test.effect-add", signature.clone(), 5);
        let term = typed_transform_effect_term(
            primitive(&signature, "test.effect-add", None),
            TransformDatum::atom(sort("source"), 7_i64),
            TransformExecutionEnvironment::offline(1, 8).unwrap(),
        )
        .unwrap();
        let mut handler = TransformEffectHandler::new(Arc::new(registry));
        let result = run(term, &mut handler).unwrap().unwrap();
        assert_eq!(atom(result.outputs()[0].datum()), 12);
    }
}
