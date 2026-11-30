//! Lowering and execution support for objective-bearing `solve` blocks.
//!
//! The parser-facing types in this module deliberately contain only ordinary
//! data. Lowering reuses [`neume_analysis::Objective`] and
//! [`neume_solve::Optimizer`] rather than introducing a second objective or
//! optimization vocabulary in the DSL crate.

use neume_analysis::{
    AnalysisCtx, AnalysisSearchObjective, AnalyzerRegistry, Axis, DistKind, Objective,
    ObjectiveError, OnsetDensity, SearchAnalysisError, Target, Term, search_analyzer_registry,
};
use neume_solve::{CoolingSchedule, OptResult, OptimizeError, Optimizer, ScoreCsp, optimize};
use serde::{Deserialize, Serialize};

/// Default maximum repair steps for `min_conflicts`.
pub const DEFAULT_MIN_CONFLICTS_MAX_ITERS: u32 = 10_000;
/// Default starting temperature for `anneal`.
pub const DEFAULT_ANNEAL_TEMPERATURE: f64 = 10.0;
/// Default geometric cooling multiplier for `anneal`.
pub const DEFAULT_ANNEAL_COOLING_RATE: f64 = 0.995;
/// Default number of proposed moves for `anneal`.
pub const DEFAULT_ANNEAL_ITERATIONS: u32 = 20_000;
/// Default acceptance tolerance for `rejection`.
pub const DEFAULT_REJECTION_TOLERANCE: f64 = 0.0;
/// Default maximum number of draws for `rejection`.
pub const DEFAULT_REJECTION_MAX_DRAWS: u32 = 10_000;
/// Default number of quarter-note onset-density windows.
pub const DEFAULT_ONSET_DENSITY_WINDOWS: usize = 16;

/// Parser-facing feature application from the left side of `dist`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum ParsedFeature {
    /// `interaction(left, right)`.
    Interaction {
        /// First voice named by the source expression.
        left_voice: String,
        /// Second voice named by the source expression.
        right_voice: String,
    },
    /// `contour(voice)`.
    Contour {
        /// Voice whose up/same/down contour is measured.
        voice: String,
    },
}

/// Parser-facing target from the right side of `dist`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "value")]
pub enum ParsedTarget {
    /// A named interaction recipe, such as `recipe 'hocket'`.
    Recipe(String),
    /// A literal feature target vector.
    Vector(Vec<f64>),
}

/// One weighted distance term parsed from a `minimize` clause.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParsedObjectiveTerm {
    /// Feature expression evaluated on each complete realization.
    pub feature: ParsedFeature,
    /// Target compared to the extracted feature.
    pub target: ParsedTarget,
    /// Finite non-negative multiplier.
    pub weight: f64,
}

impl ParsedObjectiveTerm {
    /// Construct `dist(interaction(left, right), recipe name) weight weight`.
    #[must_use]
    pub fn interaction_recipe(
        left_voice: impl Into<String>,
        right_voice: impl Into<String>,
        recipe: impl Into<String>,
        weight: f64,
    ) -> Self {
        Self {
            feature: ParsedFeature::Interaction {
                left_voice: left_voice.into(),
                right_voice: right_voice.into(),
            },
            target: ParsedTarget::Recipe(recipe.into()),
            weight,
        }
    }

    /// Construct `dist(contour(voice), target values) weight weight`.
    #[must_use]
    pub fn contour_target(
        voice: impl Into<String>,
        values: impl IntoIterator<Item = f64>,
        weight: f64,
    ) -> Self {
        Self {
            feature: ParsedFeature::Contour {
                voice: voice.into(),
            },
            target: ParsedTarget::Vector(values.into_iter().collect()),
            weight,
        }
    }
}

/// A parsed weighted objective.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParsedObjective {
    /// Stable objective name used by diagnostics.
    pub name: String,
    /// Terms joined with `+` in source order.
    pub terms: Vec<ParsedObjectiveTerm>,
}

impl ParsedObjective {
    /// Construct a parser-facing objective declaration.
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        terms: impl IntoIterator<Item = ParsedObjectiveTerm>,
    ) -> Self {
        Self {
            name: name.into(),
            terms: terms.into_iter().collect(),
        }
    }
}

/// Parser-facing selection from `optimize with`.
///
/// Optional fields receive the documented module defaults during lowering.
/// Supplying only `anneal(seed: 7)`, for example, uses temperature `10.0`,
/// cooling rate `0.995`, and `20_000` proposed moves.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum ParsedOptimizer {
    /// Exact exhaustive search with admissible-bound pruning.
    BranchBound,
    /// Seeded local repair over complete assignments.
    MinConflicts {
        /// Reproducibility seed.
        seed: u64,
        /// Repair-step limit, defaulting to
        /// [`DEFAULT_MIN_CONFLICTS_MAX_ITERS`].
        max_iters: Option<u32>,
    },
    /// Seeded geometric simulated annealing.
    Anneal {
        /// Reproducibility seed.
        seed: u64,
        /// Initial temperature, defaulting to
        /// [`DEFAULT_ANNEAL_TEMPERATURE`].
        initial_temperature: Option<f64>,
        /// Per-step multiplier, defaulting to
        /// [`DEFAULT_ANNEAL_COOLING_RATE`].
        cooling_rate: Option<f64>,
        /// Move count, defaulting to [`DEFAULT_ANNEAL_ITERATIONS`].
        iterations: Option<u32>,
    },
    /// Seeded random generation with early acceptance.
    Rejection {
        /// Reproducibility seed.
        seed: u64,
        /// Early-acceptance threshold, defaulting to
        /// [`DEFAULT_REJECTION_TOLERANCE`].
        tolerance: Option<f64>,
        /// Draw limit, defaulting to [`DEFAULT_REJECTION_MAX_DRAWS`].
        max_draws: Option<u32>,
    },
}

impl ParsedOptimizer {
    /// Construct `min_conflicts(seed: seed)` with its default step budget.
    #[must_use]
    pub const fn min_conflicts(seed: u64) -> Self {
        Self::MinConflicts {
            seed,
            max_iters: None,
        }
    }

    /// Construct `anneal(seed: seed)` with its default cooling schedule.
    #[must_use]
    pub const fn anneal(seed: u64) -> Self {
        Self::Anneal {
            seed,
            initial_temperature: None,
            cooling_rate: None,
            iterations: None,
        }
    }

    /// Construct `rejection(seed: seed)` with its default threshold and draw
    /// budget.
    #[must_use]
    pub const fn rejection(seed: u64) -> Self {
        Self::Rejection {
            seed,
            tolerance: None,
            max_draws: None,
        }
    }
}

/// Complete parser-facing objective solve clause.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObjectiveSolveSpec {
    /// Weighted objective declared by `minimize`.
    pub objective: ParsedObjective,
    /// Interpreter declared by `optimize with`.
    pub optimizer: ParsedOptimizer,
}

/// Analyzer construction parameters for one solve execution.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjectiveAnalysisConfig {
    /// Shared analysis context.
    pub context: AnalysisCtx,
    /// Width of one onset-density feature window in ticks.
    pub onset_window_ticks: i64,
    /// Number of onset-density feature windows.
    pub onset_windows: usize,
}

impl Default for ObjectiveAnalysisConfig {
    fn default() -> Self {
        let context = AnalysisCtx::standard();
        Self {
            onset_window_ticks: i64::from(context.ppq),
            context,
            onset_windows: DEFAULT_ONSET_DENSITY_WINDOWS,
        }
    }
}

/// Fully lowered objective and the registry/context that interpret it.
///
/// The evaluator borrows these values and is produced by [`Self::evaluator`],
/// avoiding a self-referential owning wrapper.
pub struct LoweredObjective {
    objective: Objective,
    registry: AnalyzerRegistry,
    context: AnalysisCtx,
}

impl LoweredObjective {
    /// Lower an objective and build the complete search analyzer registry.
    ///
    /// # Errors
    ///
    /// Returns a source-oriented diagnostic for invalid terms, objective
    /// invariants, or density analyzer configuration.
    pub fn new(
        parsed: &ParsedObjective,
        config: &ObjectiveAnalysisConfig,
    ) -> Result<Self, ObjectiveSolveError> {
        let objective = lower_objective(parsed)?;
        let density = OnsetDensity::new(config.onset_window_ticks, config.onset_windows)?;
        let registry = search_analyzer_registry(&config.context, density)?;
        Ok(Self {
            objective,
            registry,
            context: config.context.clone(),
        })
    }

    /// Shared declarative objective after lowering.
    #[must_use]
    pub const fn objective(&self) -> &Objective {
        &self.objective
    }

    /// Analyzer registry used by this execution.
    #[must_use]
    pub const fn registry(&self) -> &AnalyzerRegistry {
        &self.registry
    }

    /// Analysis context used by this execution.
    #[must_use]
    pub const fn context(&self) -> &AnalysisCtx {
        &self.context
    }

    /// Construct the cycle-free solver evaluator over the owned analysis
    /// values.
    #[must_use]
    pub const fn evaluator(&self) -> AnalysisSearchObjective<'_> {
        AnalysisSearchObjective::new(&self.objective, &self.registry, &self.context)
    }

    /// Optimize an existing finite-domain score problem.
    ///
    /// # Errors
    ///
    /// Returns invalid optimizer configuration, objective evaluation, or
    /// unsatisfiable-problem diagnostics.
    pub fn optimize(
        &self,
        csp: &ScoreCsp,
        parsed: &ParsedOptimizer,
    ) -> Result<OptResult, ObjectiveSolveError> {
        let optimizer = lower_optimizer(parsed)?;
        Ok(optimize(csp, &self.evaluator(), &optimizer)?)
    }
}

/// Lower a parsed objective into the one shared analysis representation.
///
/// # Errors
///
/// Rejects empty names, invalid feature-target pairings, non-finite vectors,
/// and negative or non-finite weights.
pub fn lower_objective(parsed: &ParsedObjective) -> Result<Objective, ObjectiveSolveError> {
    let terms = parsed
        .terms
        .iter()
        .enumerate()
        .map(|(index, term)| lower_term(index, term))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Objective::new(parsed.name.clone(), terms)?)
}

/// Lower a parser-facing optimizer selection.
///
/// # Errors
///
/// Rejects zero iteration/draw limits, invalid annealing schedules, and
/// negative or non-finite rejection tolerances.
pub fn lower_optimizer(parsed: &ParsedOptimizer) -> Result<Optimizer, ObjectiveSolveError> {
    match *parsed {
        ParsedOptimizer::BranchBound => Ok(Optimizer::BranchAndBound),
        ParsedOptimizer::MinConflicts { seed, max_iters } => {
            let max_iters = max_iters.unwrap_or(DEFAULT_MIN_CONFLICTS_MAX_ITERS);
            if max_iters == 0 {
                return Err(ObjectiveSolveError::InvalidOptimizer(
                    "min-conflicts iteration count must be positive".into(),
                ));
            }
            Ok(Optimizer::MinConflicts { seed, max_iters })
        }
        ParsedOptimizer::Anneal {
            seed,
            initial_temperature,
            cooling_rate,
            iterations,
        } => Ok(Optimizer::Anneal {
            seed,
            schedule: CoolingSchedule::new(
                initial_temperature.unwrap_or(DEFAULT_ANNEAL_TEMPERATURE),
                cooling_rate.unwrap_or(DEFAULT_ANNEAL_COOLING_RATE),
                iterations.unwrap_or(DEFAULT_ANNEAL_ITERATIONS),
            )?,
        }),
        ParsedOptimizer::Rejection {
            seed,
            tolerance,
            max_draws,
        } => {
            let tolerance = tolerance.unwrap_or(DEFAULT_REJECTION_TOLERANCE);
            let max_draws = max_draws.unwrap_or(DEFAULT_REJECTION_MAX_DRAWS);
            if !tolerance.is_finite() || tolerance < 0.0 {
                return Err(ObjectiveSolveError::InvalidOptimizer(
                    "rejection tolerance must be finite and non-negative".into(),
                ));
            }
            if max_draws == 0 {
                return Err(ObjectiveSolveError::InvalidOptimizer(
                    "rejection draw count must be positive".into(),
                ));
            }
            Ok(Optimizer::Rejection {
                seed,
                tolerance,
                max_draws,
            })
        }
    }
}

/// Build, lower, and execute a complete objective solve specification.
///
/// # Errors
///
/// Returns any lowering, registry, objective evaluation, optimizer
/// configuration, or search failure.
pub fn optimize_score_csp(
    csp: &ScoreCsp,
    spec: &ObjectiveSolveSpec,
    config: &ObjectiveAnalysisConfig,
) -> Result<OptResult, ObjectiveSolveError> {
    LoweredObjective::new(&spec.objective, config)?.optimize(csp, &spec.optimizer)
}

/// Failure while lowering or executing an objective-bearing solve block.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum ObjectiveSolveError {
    /// One source term combines unsupported expressions or invalid values.
    #[error("objective term {term}: {detail}")]
    InvalidTerm {
        /// Zero-based term position.
        term: usize,
        /// Source-oriented explanation.
        detail: String,
    },
    /// The shared objective representation rejected a declaration.
    #[error(transparent)]
    Objective(#[from] ObjectiveError),
    /// Search analyzer registry construction failed.
    #[error(transparent)]
    Analysis(#[from] SearchAnalysisError),
    /// Optimizer selection or execution failed.
    #[error(transparent)]
    Optimize(#[from] OptimizeError),
    /// Parser-facing optimizer parameters are invalid.
    #[error("invalid optimizer configuration: {0}")]
    InvalidOptimizer(String),
}

fn lower_term(index: usize, parsed: &ParsedObjectiveTerm) -> Result<Term, ObjectiveSolveError> {
    validate_weight(index, parsed.weight)?;
    match (&parsed.feature, &parsed.target) {
        (
            ParsedFeature::Interaction {
                left_voice,
                right_voice,
            },
            ParsedTarget::Recipe(recipe),
        ) => {
            validate_name(index, "left interaction voice", left_voice)?;
            validate_name(index, "right interaction voice", right_voice)?;
            validate_name(index, "interaction recipe", recipe)?;
            if left_voice == right_voice {
                return Err(invalid_term(
                    index,
                    "interaction requires two distinct voices",
                ));
            }
            if neume_analysis::interaction_recipe_target(recipe).is_none() {
                return Err(invalid_term(
                    index,
                    format!("unknown interaction recipe `{recipe}`"),
                ));
            }
            Ok(Term::new(
                format!("{left_voice}+{right_voice}"),
                "interaction",
                Target::Genre {
                    name: recipe.clone(),
                    axis: Axis::Interaction,
                },
                DistKind::FromSpace,
                parsed.weight,
            )?)
        }
        (ParsedFeature::Contour { voice }, ParsedTarget::Vector(values)) => {
            validate_name(index, "contour voice", voice)?;
            if values.len() != 3 {
                return Err(invalid_term(
                    index,
                    format!(
                        "contour target must have three up/same/down coordinates, found {}",
                        values.len()
                    ),
                ));
            }
            if let Some((coordinate, value)) = values
                .iter()
                .copied()
                .enumerate()
                .find(|(_, value)| !value.is_finite())
            {
                return Err(invalid_term(
                    index,
                    format!("contour target coordinate {coordinate} is not finite: {value}"),
                ));
            }
            Ok(Term::new(
                voice,
                "contour",
                Target::Vector(values.clone()),
                DistKind::FromSpace,
                parsed.weight,
            )?)
        }
        (ParsedFeature::Interaction { .. }, ParsedTarget::Vector(_)) => Err(invalid_term(
            index,
            "interaction must be compared with a named recipe",
        )),
        (ParsedFeature::Contour { .. }, ParsedTarget::Recipe(_)) => Err(invalid_term(
            index,
            "contour must be compared with a three-coordinate target vector",
        )),
    }
}

fn validate_weight(index: usize, weight: f64) -> Result<(), ObjectiveSolveError> {
    if weight.is_finite() && weight >= 0.0 {
        Ok(())
    } else {
        Err(invalid_term(
            index,
            format!("weight must be finite and non-negative, found {weight}"),
        ))
    }
}

fn validate_name(index: usize, what: &str, value: &str) -> Result<(), ObjectiveSolveError> {
    if value.trim().is_empty() {
        Err(invalid_term(index, format!("{what} cannot be empty")))
    } else {
        Ok(())
    }
}

fn invalid_term(index: usize, detail: impl Into<String>) -> ObjectiveSolveError {
    ObjectiveSolveError::InvalidTerm {
        term: index,
        detail: detail.into(),
    }
}

#[cfg(test)]
mod tests {
    use neume_core::{HarmonicContext, PPQ, RhythmicContext, Ticks};
    use neume_solve::{
        FieldKind, Optimality, PatternTemplate, Slot, SlotValue, VarId, VarSpec, VoiceTemplate,
    };

    use super::*;

    struct Chromatic;

    impl HarmonicContext for Chromatic {
        fn name(&self) -> &'static str {
            "chromatic"
        }

        fn pitch_classes_at(&self, _tick: Ticks) -> Vec<u8> {
            (0..12).collect()
        }

        fn root_at(&self, _tick: Ticks) -> u8 {
            0
        }
    }

    struct FlatRhythm;

    impl RhythmicContext for FlatRhythm {
        fn name(&self) -> &'static str {
            "flat"
        }

        fn strong_positions(&self, _start_tick: Ticks, _end_tick: Ticks) -> Vec<Ticks> {
            Vec::new()
        }

        fn weak_positions(&self, _start_tick: Ticks, _end_tick: Ticks) -> Vec<Ticks> {
            Vec::new()
        }

        fn metric_weight(&self, _tick: Ticks) -> f64 {
            1.0
        }
    }

    #[test]
    fn negative_weight_is_rejected_at_the_dsl_boundary() {
        let parsed = ParsedObjective::new(
            "invalid",
            [ParsedObjectiveTerm::contour_target(
                "alto",
                [1.0, 0.0, 0.0],
                -0.5,
            )],
        );
        let error = lower_objective(&parsed).unwrap_err();
        assert_eq!(
            error,
            ObjectiveSolveError::InvalidTerm {
                term: 0,
                detail: "weight must be finite and non-negative, found -0.5".into(),
            }
        );
    }

    #[test]
    fn interaction_and_contour_lower_to_the_shared_objective() {
        let parsed = ParsedObjective::new(
            "texture",
            [
                ParsedObjectiveTerm::interaction_recipe("alto", "tenor", "hocket", 1.0),
                ParsedObjectiveTerm::contour_target("alto", [1.0, 0.0, 1.0], 0.5),
            ],
        );
        let objective = lower_objective(&parsed).unwrap();
        assert_eq!(objective.terms[0].voice, "alto+tenor");
        assert_eq!(objective.terms[0].analyzer, "interaction");
        assert!(matches!(
            objective.terms[0].target,
            Target::Genre {
                ref name,
                axis: Axis::Interaction
            } if name == "hocket"
        ));
        assert_eq!(objective.terms[1].analyzer, "contour");
    }

    #[test]
    fn anneal_shorthand_uses_documented_defaults() {
        let optimizer = lower_optimizer(&ParsedOptimizer::anneal(7)).unwrap();
        assert_eq!(
            optimizer,
            Optimizer::Anneal {
                seed: 7,
                schedule: CoolingSchedule::new(
                    DEFAULT_ANNEAL_TEMPERATURE,
                    DEFAULT_ANNEAL_COOLING_RATE,
                    DEFAULT_ANNEAL_ITERATIONS,
                )
                .unwrap(),
            }
        );
    }

    #[test]
    fn branch_bound_executes_a_contour_objective() {
        let template = PatternTemplate::new(
            "contour",
            vec![VoiceTemplate::new(
                "alto",
                vec![
                    Slot::new(
                        0,
                        SlotValue::Var(VarId(0)),
                        SlotValue::Fixed(0),
                        SlotValue::Fixed(80),
                    ),
                    Slot::new(
                        PPQ,
                        SlotValue::Var(VarId(1)),
                        SlotValue::Fixed(0),
                        SlotValue::Fixed(80),
                    ),
                ],
            )],
            vec![
                VarSpec::new(VarId(0), FieldKind::Pitch, [60, 64]),
                VarSpec::new(VarId(1), FieldKind::Pitch, [60, 64]),
            ],
            vec![PPQ],
        );
        let csp = ScoreCsp::from_template(&template, &Chromatic, &FlatRhythm).unwrap();
        let spec = ObjectiveSolveSpec {
            objective: ParsedObjective::new(
                "ascending",
                [ParsedObjectiveTerm::contour_target(
                    "alto",
                    [1.0, 0.0, 0.0],
                    1.0,
                )],
            ),
            optimizer: ParsedOptimizer::BranchBound,
        };
        let result = optimize_score_csp(&csp, &spec, &ObjectiveAnalysisConfig::default()).unwrap();
        assert_eq!(result.optimality, Optimality::Proved);
        assert!(result.value.abs() < f64::EPSILON);
        assert!(result.assignment[&VarId(0)] < result.assignment[&VarId(1)]);
    }
}
