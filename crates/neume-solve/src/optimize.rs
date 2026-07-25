//! Exact and stochastic objective interpreters.

use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};

use crate::domain::{DomStore, VarId};
use crate::objective::{ObjectiveEvalError, ObjectiveEvaluator, checked_objective_value};
use crate::propagate::propagate_fixpoint;
use crate::{Assignment, ScoreCsp};

/// Geometric simulated-annealing schedule.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoolingSchedule {
    /// Temperature used for the first proposed move.
    pub initial_temperature: f64,
    /// Multiplier applied after every iteration, in the open interval `(0, 1)`.
    pub cooling_rate: f64,
    /// Number of proposed moves.
    pub iterations: u32,
}

impl CoolingSchedule {
    /// Construct a checked geometric schedule.
    ///
    /// # Errors
    ///
    /// Rejects non-finite temperatures, non-positive temperatures, cooling
    /// rates outside `(0, 1)`, and zero iterations.
    pub fn new(
        initial_temperature: f64,
        cooling_rate: f64,
        iterations: u32,
    ) -> Result<Self, OptimizeError> {
        let schedule = Self {
            initial_temperature,
            cooling_rate,
            iterations,
        };
        schedule.validate()?;
        Ok(schedule)
    }

    fn validate(self) -> Result<(), OptimizeError> {
        if !self.initial_temperature.is_finite() || self.initial_temperature <= 0.0 {
            return Err(OptimizeError::InvalidConfiguration(
                "annealing temperature must be finite and positive".into(),
            ));
        }
        if !self.cooling_rate.is_finite() || self.cooling_rate <= 0.0 || self.cooling_rate >= 1.0 {
            return Err(OptimizeError::InvalidConfiguration(
                "annealing cooling rate must be finite and between zero and one".into(),
            ));
        }
        if self.iterations == 0 {
            return Err(OptimizeError::InvalidConfiguration(
                "annealing iteration count must be positive".into(),
            ));
        }
        Ok(())
    }
}

/// Objective search interpreter.
#[derive(Clone, Debug, PartialEq)]
pub enum Optimizer {
    /// Exhaustive depth-first search with admissible-bound pruning.
    BranchAndBound,
    /// Seeded local repair over complete assignments.
    MinConflicts {
        /// Reproducibility seed.
        seed: u64,
        /// Maximum repair iterations.
        max_iters: u32,
    },
    /// Seeded simulated annealing over the feasible neighborhood.
    Anneal {
        /// Reproducibility seed.
        seed: u64,
        /// Temperature schedule.
        schedule: CoolingSchedule,
    },
    /// Seeded random generation with an early acceptance threshold.
    Rejection {
        /// Reproducibility seed.
        seed: u64,
        /// Stop after finding a solution at or below this score.
        tolerance: f64,
        /// Maximum random draws.
        max_draws: u32,
    },
}

/// Strength of an optimizer's result claim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Optimality {
    /// Exhaustive search proved no better feasible assignment exists.
    Proved,
    /// A stochastic search returns its best observed feasible assignment.
    BestEffort,
}

/// Best feasible assignment found by an optimizer.
#[derive(Clone, Debug, PartialEq)]
pub struct OptResult {
    /// Complete satisfying assignment.
    pub assignment: Assignment,
    /// Objective score for `assignment`.
    pub value: f64,
    /// Strength of the result claim.
    pub optimality: Optimality,
}

/// Optimization failure.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum OptimizeError {
    /// The CSP has no satisfying complete assignment.
    #[error("constraint problem has no solution")]
    NoSolution,
    /// An optimizer parameter is invalid.
    #[error("invalid optimizer configuration: {0}")]
    InvalidConfiguration(String),
    /// Objective extraction or scoring failed.
    #[error(transparent)]
    Objective(#[from] ObjectiveEvalError),
}

/// Optimize a finite-domain score problem with a selected interpreter.
///
/// # Errors
///
/// Returns a typed error for an unsatisfiable problem, invalid optimizer
/// parameters, or objective evaluation failure.
pub fn optimize(
    csp: &ScoreCsp,
    objective: &dyn ObjectiveEvaluator,
    optimizer: &Optimizer,
) -> Result<OptResult, OptimizeError> {
    match optimizer {
        Optimizer::BranchAndBound => branch_and_bound(csp, objective),
        Optimizer::MinConflicts { seed, max_iters } => {
            min_conflicts(csp, objective, *seed, *max_iters)
        }
        Optimizer::Anneal { seed, schedule } => anneal(csp, objective, *seed, *schedule),
        Optimizer::Rejection {
            seed,
            tolerance,
            max_draws,
        } => rejection(csp, objective, *seed, *tolerance, *max_draws),
    }
}

fn branch_and_bound(
    csp: &ScoreCsp,
    objective: &dyn ObjectiveEvaluator,
) -> Result<OptResult, OptimizeError> {
    let mut store = csp.domains().clone();
    if propagate_fixpoint(csp.propagators(), &mut store).is_err() {
        return Err(OptimizeError::NoSolution);
    }
    let mut incumbent = None;
    branch(csp, objective, &mut store, &mut incumbent)?;
    incumbent
        .map(|mut result: OptResult| {
            result.optimality = Optimality::Proved;
            result
        })
        .ok_or(OptimizeError::NoSolution)
}

fn branch(
    csp: &ScoreCsp,
    objective: &dyn ObjectiveEvaluator,
    store: &mut DomStore,
    incumbent: &mut Option<OptResult>,
) -> Result<(), OptimizeError> {
    if propagate_fixpoint(csp.propagators(), store).is_err() {
        return Ok(());
    }
    let lower_bound = checked_objective_value("lower bound", objective.lower_bound(csp, store)?)?;
    if incumbent
        .as_ref()
        .is_some_and(|best| lower_bound >= best.value)
    {
        return Ok(());
    }
    let Some(var) = choose_min_domain(store) else {
        let Some(assignment) = complete_assignment(store) else {
            return Ok(());
        };
        if !satisfied(csp, &assignment) {
            return Ok(());
        }
        let value = checked_objective_value("score", objective.score(csp, &assignment)?)?;
        if incumbent
            .as_ref()
            .is_none_or(|best| better(value, &assignment, best))
        {
            *incumbent = Some(OptResult {
                assignment,
                value,
                optimality: Optimality::Proved,
            });
        }
        return Ok(());
    };
    let values = store.domain(var).iter().collect::<Vec<_>>();
    for value in values {
        let mark = store.mark();
        if store.assign(var, value) {
            branch(csp, objective, store, incumbent)?;
        }
        store.undo_to(mark);
    }
    Ok(())
}

fn min_conflicts(
    csp: &ScoreCsp,
    objective: &dyn ObjectiveEvaluator,
    seed: u64,
    max_iters: u32,
) -> Result<OptResult, OptimizeError> {
    if max_iters == 0 {
        return Err(OptimizeError::InvalidConfiguration(
            "min-conflicts iteration count must be positive".into(),
        ));
    }
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let mut current = random_assignment(csp.domains(), &mut rng)?;
    let mut best = feasible_result(csp, objective, &current)?;

    for _ in 0..max_iters {
        if csp.domains().is_empty() {
            break;
        }
        let conflicts = conflicting_variables(csp, &current);
        let var = if conflicts.is_empty() {
            VarId(random_index(csp.domains().len(), &mut rng))
        } else {
            conflicts[random_index(conflicts.len(), &mut rng)]
        };
        let mut candidates = csp
            .domains()
            .domain(var)
            .iter()
            .map(|value| {
                let mut candidate = current.clone();
                candidate.insert(var, value);
                let conflicts = conflict_count(csp, &candidate);
                let score = objective
                    .score(csp, &candidate)
                    .and_then(|value| checked_objective_value("score", value));
                (candidate, conflicts, score)
            })
            .collect::<Vec<_>>();
        candidates.sort_by(|left, right| {
            left.1
                .cmp(&right.1)
                .then_with(|| compare_scores(&left.2, &right.2))
                .then_with(|| left.0.cmp(&right.0))
        });
        let best_conflicts = candidates[0].1;
        let best_score = candidates[0].2.as_ref().ok().copied();
        let tied = candidates
            .iter()
            .take_while(|candidate| {
                candidate.1 == best_conflicts && candidate.2.as_ref().ok().copied() == best_score
            })
            .count();
        current = candidates.swap_remove(random_index(tied, &mut rng)).0;
        update_best(csp, objective, &current, &mut best)?;
    }
    if let Some(best) = best {
        Ok(best)
    } else {
        first_feasible(csp, objective)?.ok_or(OptimizeError::NoSolution)
    }
}

fn anneal(
    csp: &ScoreCsp,
    objective: &dyn ObjectiveEvaluator,
    seed: u64,
    schedule: CoolingSchedule,
) -> Result<OptResult, OptimizeError> {
    schedule.validate()?;
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let mut current = first_feasible(csp, objective)?.ok_or(OptimizeError::NoSolution)?;
    let mut best = current.clone();
    let mut temperature = schedule.initial_temperature;
    for _ in 0..schedule.iterations {
        if csp.domains().is_empty() {
            break;
        }
        let var = VarId(random_index(csp.domains().len(), &mut rng));
        let values = csp.domains().domain(var).iter().collect::<Vec<_>>();
        let value = values[random_index(values.len(), &mut rng)];
        let mut candidate_assignment = current.assignment.clone();
        candidate_assignment.insert(var, value);
        if satisfied(csp, &candidate_assignment) {
            let candidate_value =
                checked_objective_value("score", objective.score(csp, &candidate_assignment)?)?;
            let delta = candidate_value - current.value;
            let random_unit = f64::from(rng.next_u32()) / f64::from(u32::MAX);
            if delta <= 0.0 || random_unit < (-delta / temperature).exp() {
                current = OptResult {
                    assignment: candidate_assignment,
                    value: candidate_value,
                    optimality: Optimality::BestEffort,
                };
                if better(current.value, &current.assignment, &best) {
                    best = current.clone();
                }
            }
        }
        temperature *= schedule.cooling_rate;
    }
    Ok(best)
}

fn rejection(
    csp: &ScoreCsp,
    objective: &dyn ObjectiveEvaluator,
    seed: u64,
    tolerance: f64,
    max_draws: u32,
) -> Result<OptResult, OptimizeError> {
    if !tolerance.is_finite() || tolerance < 0.0 {
        return Err(OptimizeError::InvalidConfiguration(
            "rejection tolerance must be finite and non-negative".into(),
        ));
    }
    if max_draws == 0 {
        return Err(OptimizeError::InvalidConfiguration(
            "rejection draw count must be positive".into(),
        ));
    }
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let mut best = None;
    for _ in 0..max_draws {
        let assignment = random_assignment(csp.domains(), &mut rng)?;
        update_best(csp, objective, &assignment, &mut best)?;
        if best
            .as_ref()
            .is_some_and(|result| result.value <= tolerance)
        {
            break;
        }
    }
    if let Some(best) = best {
        Ok(best)
    } else {
        first_feasible(csp, objective)?.ok_or(OptimizeError::NoSolution)
    }
}

fn update_best(
    csp: &ScoreCsp,
    objective: &dyn ObjectiveEvaluator,
    assignment: &Assignment,
    best: &mut Option<OptResult>,
) -> Result<(), OptimizeError> {
    if !satisfied(csp, assignment) {
        return Ok(());
    }
    let value = checked_objective_value("score", objective.score(csp, assignment)?)?;
    if best
        .as_ref()
        .is_none_or(|incumbent| better(value, assignment, incumbent))
    {
        *best = Some(OptResult {
            assignment: assignment.clone(),
            value,
            optimality: Optimality::BestEffort,
        });
    }
    Ok(())
}

fn feasible_result(
    csp: &ScoreCsp,
    objective: &dyn ObjectiveEvaluator,
    assignment: &Assignment,
) -> Result<Option<OptResult>, OptimizeError> {
    let mut result = None;
    update_best(csp, objective, assignment, &mut result)?;
    Ok(result)
}

fn first_feasible(
    csp: &ScoreCsp,
    objective: &dyn ObjectiveEvaluator,
) -> Result<Option<OptResult>, OptimizeError> {
    let Some(assignment) = csp.solve().next() else {
        return Ok(None);
    };
    feasible_result(csp, objective, &assignment)
}

fn better(value: f64, assignment: &Assignment, incumbent: &OptResult) -> bool {
    match value.total_cmp(&incumbent.value) {
        std::cmp::Ordering::Less => true,
        std::cmp::Ordering::Equal => assignment < &incumbent.assignment,
        std::cmp::Ordering::Greater => false,
    }
}

fn compare_scores(
    left: &Result<f64, ObjectiveEvalError>,
    right: &Result<f64, ObjectiveEvalError>,
) -> std::cmp::Ordering {
    match (left, right) {
        (Ok(left), Ok(right)) => left.total_cmp(right),
        (Ok(_), Err(_)) => std::cmp::Ordering::Less,
        (Err(_), Ok(_)) => std::cmp::Ordering::Greater,
        (Err(_), Err(_)) => std::cmp::Ordering::Equal,
    }
}

fn choose_min_domain(store: &DomStore) -> Option<VarId> {
    (0..store.len())
        .map(VarId)
        .filter(|var| store.domain(*var).len() > 1)
        .min_by_key(|var| (store.domain(*var).len(), *var))
}

fn complete_assignment(store: &DomStore) -> Option<Assignment> {
    (0..store.len())
        .map(VarId)
        .map(|var| store.domain(var).is_singleton().map(|value| (var, value)))
        .collect()
}

fn random_assignment(store: &DomStore, rng: &mut ChaCha8Rng) -> Result<Assignment, OptimizeError> {
    (0..store.len())
        .map(VarId)
        .map(|var| {
            let values = store.domain(var).iter().collect::<Vec<_>>();
            if values.is_empty() {
                Err(OptimizeError::NoSolution)
            } else {
                Ok((var, values[random_index(values.len(), rng)]))
            }
        })
        .collect()
}

fn random_index(length: usize, rng: &mut ChaCha8Rng) -> usize {
    debug_assert!(length > 0);
    (rng.next_u64() % length as u64) as usize
}

fn satisfied(csp: &ScoreCsp, assignment: &Assignment) -> bool {
    csp.propagators()
        .iter()
        .all(|propagator| propagator.is_satisfied(assignment))
}

fn conflict_count(csp: &ScoreCsp, assignment: &Assignment) -> usize {
    csp.propagators()
        .iter()
        .filter(|propagator| !propagator.is_satisfied(assignment))
        .count()
}

fn conflicting_variables(csp: &ScoreCsp, assignment: &Assignment) -> Vec<VarId> {
    let mut variables = csp
        .propagators()
        .iter()
        .filter(|propagator| !propagator.is_satisfied(assignment))
        .flat_map(|propagator| propagator.scope().iter().copied())
        .collect::<Vec<_>>();
    variables.sort_unstable();
    variables.dedup();
    variables
}

#[cfg(test)]
mod tests {
    use neume_core::{HarmonicContext, RhythmicContext, Ticks};

    use super::*;
    use crate::{FieldKind, PatternTemplate, Slot, SlotValue, VarSpec, VoiceTemplate};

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

    struct Flat;

    impl RhythmicContext for Flat {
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

    struct TargetPitch(u16);

    impl ObjectiveEvaluator for TargetPitch {
        fn name(&self) -> &'static str {
            "target_pitch"
        }

        fn score(
            &self,
            _csp: &ScoreCsp,
            assignment: &Assignment,
        ) -> Result<f64, ObjectiveEvalError> {
            Ok((f64::from(assignment[&VarId(0)]) - f64::from(self.0)).abs())
        }

        fn lower_bound(
            &self,
            _csp: &ScoreCsp,
            store: &DomStore,
        ) -> Result<f64, ObjectiveEvalError> {
            let domain = store.domain(VarId(0));
            let target = self.0;
            Ok(if domain.contains(target) {
                0.0
            } else {
                let low = domain.min().unwrap_or(target);
                let high = domain.max().unwrap_or(target);
                f64::from(low.abs_diff(target).min(high.abs_diff(target)))
            })
        }
    }

    fn problem() -> ScoreCsp {
        ScoreCsp::from_template(
            &PatternTemplate::new(
                "opt",
                vec![VoiceTemplate::new(
                    "voice",
                    vec![Slot::new(
                        0,
                        SlotValue::Var(VarId(0)),
                        SlotValue::Fixed(0),
                        SlotValue::Fixed(100),
                    )],
                )],
                vec![VarSpec::new(VarId(0), FieldKind::Pitch, [60, 62, 64, 65])],
                vec![120],
            ),
            &Chromatic,
            &Flat,
        )
        .unwrap()
    }

    #[test]
    fn objective_branch_and_bound_agrees_with_brute_force() {
        let csp = problem();
        let objective = TargetPitch(64);
        let expected = csp
            .enumerate_solutions(usize::MAX)
            .into_iter()
            .map(|assignment| {
                let value = objective.score(&csp, &assignment).unwrap();
                (assignment, value)
            })
            .min_by(|left, right| left.1.total_cmp(&right.1))
            .unwrap();
        let actual = optimize(&csp, &objective, &Optimizer::BranchAndBound).unwrap();
        assert_eq!(actual.optimality, Optimality::Proved);
        assert_eq!(actual.assignment, expected.0);
        assert!((actual.value - expected.1).abs() < f64::EPSILON);
    }

    #[test]
    fn objective_stochastic_optimizers_are_seed_reproducible_and_honest() {
        let csp = problem();
        let objective = TargetPitch(64);
        let optimizers = [
            Optimizer::MinConflicts {
                seed: 7,
                max_iters: 32,
            },
            Optimizer::Anneal {
                seed: 7,
                schedule: CoolingSchedule::new(2.0, 0.95, 32).unwrap(),
            },
            Optimizer::Rejection {
                seed: 7,
                tolerance: 0.0,
                max_draws: 32,
            },
        ];
        for optimizer in optimizers {
            let left = optimize(&csp, &objective, &optimizer).unwrap();
            let right = optimize(&csp, &objective, &optimizer).unwrap();
            assert_eq!(left, right);
            assert_eq!(left.optimality, Optimality::BestEffort);
            assert!(csp.certify(&left.assignment).is_empty());
        }
    }

    #[test]
    fn objective_invalid_optimizer_parameters_are_rejected() {
        let csp = problem();
        let objective = TargetPitch(64);
        assert!(
            optimize(
                &csp,
                &objective,
                &Optimizer::Rejection {
                    seed: 0,
                    tolerance: -1.0,
                    max_draws: 1,
                },
            )
            .is_err()
        );
        assert!(CoolingSchedule::new(0.0, 0.9, 1).is_err());
    }
}
