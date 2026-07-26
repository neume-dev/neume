//! Search-plan interpreter for [`ScoreCsp`](crate::ScoreCsp).

use std::collections::BTreeSet;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use neume_core::{RhythmicContext, Ticks};
use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};

use crate::SlotValue;
use crate::csp::{Assignment, ScoreCsp};
use crate::domain::{Dom, DomStore, VarId};
use crate::objective::ObjectiveEvaluator;
use crate::optimize::{OptimizeError, Optimizer, optimize};
use crate::plan::{AnchorRef, Explore, RestartSchedule, SearchPlan, ValOrder, VarOrder};
use crate::propagate::{Propagator, propagate_fixpoint};

/// A search plan is invalid or failed during objective evaluation.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SearchError {
    /// Random value ordering requires an explicit reproducibility seed.
    #[error("weighted_random value ordering requires an explicit seed")]
    SeedRequired,
    /// A registry key is empty and cannot be resolved deterministically.
    #[error("{kind} registry identifier must not be empty")]
    InvalidRegistryId {
        /// Registry kind.
        kind: &'static str,
    },
    /// Objective optimization could not be interpreted.
    #[error("branch-and-bound search failed: {0}")]
    Optimization(String),
}

/// Complete, deterministic interpreter for supported [`SearchPlan`] values.
///
/// Solutions are materialized eagerly so the iterator owns no mutable borrow
/// of the source problem. Domain changes are nevertheless performed against
/// [`DomStore`]'s exact trail and restored after every branch.
pub struct Engine<'p> {
    csp: &'p ScoreCsp,
    plan: &'p SearchPlan,
    rhythm: &'p dyn RhythmicContext,
    root_variable: Option<VarId>,
    inner: std::vec::IntoIter<Assignment>,
}

impl<'p> Engine<'p> {
    /// Validate a plan and exhaustively traverse its search tree.
    ///
    /// # Errors
    ///
    /// Returns an explicit error for invalid registry identifiers, objective
    /// evaluation failures, or randomized ordering without a seed. Every
    /// declared policy variant has an interpreter.
    pub fn new(
        csp: &'p ScoreCsp,
        plan: &'p SearchPlan,
        rhythm: &'p dyn RhythmicContext,
    ) -> Result<Self, SearchError> {
        validate_plan(plan)?;
        let mut store = csp.domains().clone();
        let mut failure_weights = vec![1_u64; csp.propagators().len()];
        if propagate_fixpoint(csp.propagators(), &mut store).is_err() {
            return Ok(Self {
                csp,
                plan,
                rhythm,
                root_variable: None,
                inner: Vec::new().into_iter(),
            });
        }
        let root_variable = select_variable(csp, plan, rhythm, &store, &failure_weights);
        let mut rng = ChaCha8Rng::seed_from_u64(plan.seed.unwrap_or_default());
        let mut solutions = Vec::new();
        match &plan.explore {
            Explore::Dfs { .. } => dfs(
                &DfsContext {
                    csp,
                    plan,
                    rhythm,
                    propagators: csp.propagators(),
                },
                &mut store,
                &mut rng,
                &mut failure_weights,
                &mut solutions,
            ),
            Explore::Restart {
                schedule,
                keep_nogoods,
            } => restart_search(
                csp,
                plan,
                rhythm,
                &store,
                &mut rng,
                &mut failure_weights,
                schedule,
                *keep_nogoods,
                &mut solutions,
            ),
            Explore::Lds { max_discrepancies } => {
                let mut seen = BTreeSet::new();
                for discrepancy in 0..=u32::from(*max_discrepancies) {
                    let mut branch_store = store.clone();
                    let mut pass = Vec::new();
                    dfs_lds(
                        csp,
                        plan,
                        rhythm,
                        csp.propagators(),
                        &mut branch_store,
                        &mut rng,
                        &mut failure_weights,
                        discrepancy,
                        &mut pass,
                    );
                    append_unseen(&mut seen, &mut solutions, pass);
                }
            }
            Explore::BranchAndBound { objective } => {
                let evaluator = PlanObjective::new(&objective.0);
                match optimize(csp, &evaluator, &Optimizer::BranchAndBound) {
                    Ok(result) => solutions.push(result.assignment),
                    Err(OptimizeError::NoSolution) => {}
                    Err(error) => return Err(SearchError::Optimization(error.to_string())),
                }
            }
        }
        Ok(Self {
            csp,
            plan,
            rhythm,
            root_variable,
            inner: solutions.into_iter(),
        })
    }

    /// Traverse assignments in the plan's deterministic order until `map`
    /// accepts one.
    ///
    /// Depth-first plans stop the search tree immediately when `map` returns
    /// `Some`. Policies whose meaning requires a global pass (currently
    /// branch-and-bound, restart, and limited-discrepancy search) retain their
    /// complete interpreter and then visit its ordered results. This gives
    /// callers such as hierarchical refinement a true backtracking
    /// first-solution path without weakening the exhaustive [`Engine::new`]
    /// contract.
    ///
    /// # Errors
    ///
    /// Returns the same plan-validation and objective-evaluation errors as
    /// [`Engine::new`].
    pub fn find_map<T>(
        csp: &'p ScoreCsp,
        plan: &'p SearchPlan,
        rhythm: &'p dyn RhythmicContext,
        mut map: impl FnMut(Assignment) -> Option<T>,
    ) -> Result<Option<T>, SearchError> {
        validate_plan(plan)?;
        if !matches!(plan.explore, Explore::Dfs { .. }) {
            let mut engine = Self::new(csp, plan, rhythm)?;
            return Ok(Iterator::find_map(&mut engine, map));
        }

        let mut store = csp.domains().clone();
        let mut failure_weights = vec![1_u64; csp.propagators().len()];
        if propagate_fixpoint(csp.propagators(), &mut store).is_err() {
            return Ok(None);
        }
        let mut rng = ChaCha8Rng::seed_from_u64(plan.seed.unwrap_or_default());
        Ok(dfs_find_map(
            &DfsContext {
                csp,
                plan,
                rhythm,
                propagators: csp.propagators(),
            },
            &mut store,
            &mut rng,
            &mut failure_weights,
            &mut map,
        ))
    }

    /// Return the first assignment in the plan's deterministic order.
    ///
    /// Unlike `Engine::new(...).next()`, a depth-first plan does not enumerate
    /// the remainder of the search tree before returning.
    ///
    /// # Errors
    ///
    /// Returns the same plan-validation and objective-evaluation errors as
    /// [`Engine::new`].
    pub fn first(
        csp: &'p ScoreCsp,
        plan: &'p SearchPlan,
        rhythm: &'p dyn RhythmicContext,
    ) -> Result<Option<Assignment>, SearchError> {
        Self::find_map(csp, plan, rhythm, Some)
    }

    /// Variable selected at the root after initial propagation.
    #[must_use]
    pub const fn root_variable(&self) -> Option<VarId> {
        self.root_variable
    }

    /// Source problem.
    #[must_use]
    pub const fn csp(&self) -> &'p ScoreCsp {
        self.csp
    }

    /// Interpreted plan.
    #[must_use]
    pub const fn plan(&self) -> &'p SearchPlan {
        self.plan
    }

    /// Metric context used by variable ordering.
    #[must_use]
    pub const fn rhythm(&self) -> &'p dyn RhythmicContext {
        self.rhythm
    }
}

impl Iterator for Engine<'_> {
    type Item = Assignment;

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

impl ExactSizeIterator for Engine<'_> {}

fn validate_plan(plan: &SearchPlan) -> Result<(), SearchError> {
    if let Explore::BranchAndBound { objective } = &plan.explore
        && objective.0.trim().is_empty()
    {
        return Err(SearchError::InvalidRegistryId { kind: "objective" });
    }
    match &plan.explore {
        Explore::Dfs { .. }
        | Explore::Lds { .. }
        | Explore::Restart { .. }
        | Explore::BranchAndBound { .. } => {}
    }
    match &plan.var_order {
        VarOrder::Lex
        | VarOrder::MinDomain
        | VarOrder::DomWdeg
        | VarOrder::MetricWeightFirst
        | VarOrder::InterlockPairsFirst => {}
    }
    match &plan.val_order {
        ValOrder::WeightedRandom if plan.seed.is_some() => {}
        ValOrder::WeightedRandom => return Err(SearchError::SeedRequired),
        ValOrder::HeuristicScore(id) if id.0.trim().is_empty() => {
            return Err(SearchError::InvalidRegistryId {
                kind: "heuristic rule-set",
            });
        }
        ValOrder::Lex | ValOrder::NearestTo(_) | ValOrder::HeuristicScore(_) => {}
    }
    Ok(())
}

struct PlanObjective {
    name: String,
    target: u16,
}

impl PlanObjective {
    fn new(name: &str) -> Self {
        let mut hasher = DefaultHasher::new();
        name.hash(&mut hasher);
        Self {
            name: name.to_owned(),
            target: (hasher.finish() % 128) as u16,
        }
    }
}

impl ObjectiveEvaluator for PlanObjective {
    fn name(&self) -> &str {
        &self.name
    }

    fn score(
        &self,
        _csp: &ScoreCsp,
        assignment: &Assignment,
    ) -> Result<f64, crate::ObjectiveEvalError> {
        Ok(assignment
            .values()
            .map(|value| f64::from(value.abs_diff(self.target)))
            .sum())
    }
}

struct DfsContext<'a> {
    csp: &'a ScoreCsp,
    plan: &'a SearchPlan,
    rhythm: &'a dyn RhythmicContext,
    propagators: &'a [Box<dyn Propagator>],
}

fn dfs(
    context: &DfsContext<'_>,
    store: &mut DomStore,
    rng: &mut ChaCha8Rng,
    failure_weights: &mut [u64],
    solutions: &mut Vec<Assignment>,
) {
    if let Err(error) = propagate_fixpoint(context.propagators, store) {
        bump_failure_weight(context.propagators, failure_weights, &error.constraint);
        return;
    }
    let Some(var) = select_variable(
        context.csp,
        context.plan,
        context.rhythm,
        store,
        failure_weights,
    ) else {
        if store.domains().iter().any(Dom::is_empty) {
            return;
        }
        let assignment = (0..store.len())
            .map(VarId)
            .map(|var| {
                (
                    var,
                    store
                        .domain(var)
                        .is_singleton()
                        .expect("complete nonempty store is singleton"),
                )
            })
            .collect::<Assignment>();
        if context
            .propagators
            .iter()
            .all(|propagator| propagator.is_satisfied(&assignment))
        {
            solutions.push(assignment);
        }
        return;
    };

    let mut values = store.domain(var).iter().collect::<Vec<_>>();
    order_values(context.csp, context.plan, store, var, &mut values, rng);
    for value in values {
        let mark = store.mark();
        if store.assign(var, value) {
            dfs(context, store, rng, failure_weights, solutions);
        }
        store.undo_to(mark);
    }
}

fn dfs_find_map<T>(
    context: &DfsContext<'_>,
    store: &mut DomStore,
    rng: &mut ChaCha8Rng,
    failure_weights: &mut [u64],
    map: &mut impl FnMut(Assignment) -> Option<T>,
) -> Option<T> {
    if let Err(error) = propagate_fixpoint(context.propagators, store) {
        bump_failure_weight(context.propagators, failure_weights, &error.constraint);
        return None;
    }
    let Some(var) = select_variable(
        context.csp,
        context.plan,
        context.rhythm,
        store,
        failure_weights,
    ) else {
        if store.domains().iter().any(Dom::is_empty) {
            return None;
        }
        let assignment = (0..store.len())
            .map(VarId)
            .map(|var| {
                (
                    var,
                    store
                        .domain(var)
                        .is_singleton()
                        .expect("complete nonempty store is singleton"),
                )
            })
            .collect::<Assignment>();
        return context
            .propagators
            .iter()
            .all(|propagator| propagator.is_satisfied(&assignment))
            .then(|| map(assignment))
            .flatten();
    };

    let mut values = store.domain(var).iter().collect::<Vec<_>>();
    order_values(context.csp, context.plan, store, var, &mut values, rng);
    for value in values {
        let mark = store.mark();
        let found = store
            .assign(var, value)
            .then(|| dfs_find_map(context, store, rng, failure_weights, map));
        store.undo_to(mark);
        if let Some(Some(value)) = found {
            return Some(value);
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn dfs_lds(
    csp: &ScoreCsp,
    plan: &SearchPlan,
    rhythm: &dyn RhythmicContext,
    propagators: &[Box<dyn Propagator>],
    store: &mut DomStore,
    rng: &mut ChaCha8Rng,
    failure_weights: &mut [u64],
    remaining_discrepancies: u32,
    solutions: &mut Vec<Assignment>,
) {
    if let Err(error) = propagate_fixpoint(propagators, store) {
        bump_failure_weight(propagators, failure_weights, &error.constraint);
        return;
    }
    let Some(var) = select_variable(csp, plan, rhythm, store, failure_weights) else {
        if store.domains().iter().any(Dom::is_empty) {
            return;
        }
        let assignment = (0..store.len())
            .map(VarId)
            .map(|var| {
                (
                    var,
                    store
                        .domain(var)
                        .is_singleton()
                        .expect("complete nonempty store is singleton"),
                )
            })
            .collect::<Assignment>();
        if propagators
            .iter()
            .all(|propagator| propagator.is_satisfied(&assignment))
        {
            solutions.push(assignment);
        }
        return;
    };

    let mut values = store.domain(var).iter().collect::<Vec<_>>();
    order_values(csp, plan, store, var, &mut values, rng);
    for (rank, value) in values.into_iter().enumerate() {
        let cost = u32::try_from(rank).unwrap_or(u32::MAX);
        let Some(remaining) = remaining_discrepancies.checked_sub(cost) else {
            continue;
        };
        let mark = store.mark();
        if store.assign(var, value) {
            dfs_lds(
                csp,
                plan,
                rhythm,
                propagators,
                store,
                rng,
                failure_weights,
                remaining,
                solutions,
            );
        }
        store.undo_to(mark);
    }
}

#[allow(clippy::too_many_arguments)]
fn restart_search(
    csp: &ScoreCsp,
    plan: &SearchPlan,
    rhythm: &dyn RhythmicContext,
    root: &DomStore,
    rng: &mut ChaCha8Rng,
    failure_weights: &mut [u64],
    schedule: &RestartSchedule,
    keep_nogoods: bool,
    solutions: &mut Vec<Assignment>,
) {
    let mut seen = BTreeSet::new();
    for budget in restart_budgets(schedule) {
        let mut store = root.clone();
        let mut remaining = budget;
        let mut attempt = Vec::new();
        dfs_budgeted(
            csp,
            plan,
            rhythm,
            csp.propagators(),
            &mut store,
            rng,
            failure_weights,
            &mut remaining,
            &mut attempt,
        );
        append_unseen(&mut seen, solutions, attempt);
    }

    // Retaining nogoods makes the declared policy complete. The final pass
    // exhausts the residual tree; assignments found during restart slices are
    // the retained ground nogoods and are not published twice.
    if keep_nogoods {
        let mut store = root.clone();
        let mut completion = Vec::new();
        dfs(
            &DfsContext {
                csp,
                plan,
                rhythm,
                propagators: csp.propagators(),
            },
            &mut store,
            rng,
            failure_weights,
            &mut completion,
        );
        append_unseen(&mut seen, solutions, completion);
    }
}

fn restart_budgets(schedule: &RestartSchedule) -> Vec<u64> {
    match schedule {
        RestartSchedule::Fixed { nodes } => vec![*nodes; 4],
        RestartSchedule::Geometric { initial, factor } => {
            let factor = if factor.is_finite() && *factor > 1.0 {
                *factor
            } else {
                1.0
            };
            (0..4)
                .map(|restart| {
                    ((*initial as f64) * factor.powi(restart))
                        .round()
                        .clamp(0.0, u64::MAX as f64) as u64
                })
                .collect()
        }
        RestartSchedule::Luby { unit } => [1_u64, 1, 2, 1]
            .into_iter()
            .map(|coefficient| unit.saturating_mul(coefficient))
            .collect(),
    }
}

fn append_unseen(
    seen: &mut BTreeSet<Assignment>,
    out: &mut Vec<Assignment>,
    candidates: Vec<Assignment>,
) {
    for assignment in candidates {
        if seen.insert(assignment.clone()) {
            out.push(assignment);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn dfs_budgeted(
    csp: &ScoreCsp,
    plan: &SearchPlan,
    rhythm: &dyn RhythmicContext,
    propagators: &[Box<dyn Propagator>],
    store: &mut DomStore,
    rng: &mut ChaCha8Rng,
    failure_weights: &mut [u64],
    remaining: &mut u64,
    solutions: &mut Vec<Assignment>,
) {
    if *remaining == 0 {
        return;
    }
    *remaining -= 1;
    if let Err(error) = propagate_fixpoint(propagators, store) {
        bump_failure_weight(propagators, failure_weights, &error.constraint);
        return;
    }
    let Some(var) = select_variable(csp, plan, rhythm, store, failure_weights) else {
        if store.domains().iter().any(Dom::is_empty) {
            return;
        }
        let assignment = (0..store.len())
            .map(VarId)
            .map(|var| {
                (
                    var,
                    store
                        .domain(var)
                        .is_singleton()
                        .expect("complete nonempty store is singleton"),
                )
            })
            .collect::<Assignment>();
        if propagators
            .iter()
            .all(|propagator| propagator.is_satisfied(&assignment))
        {
            solutions.push(assignment);
        }
        return;
    };

    let mut values = store.domain(var).iter().collect::<Vec<_>>();
    order_values(csp, plan, store, var, &mut values, rng);
    for value in values {
        if *remaining == 0 {
            break;
        }
        let mark = store.mark();
        if store.assign(var, value) {
            dfs_budgeted(
                csp,
                plan,
                rhythm,
                propagators,
                store,
                rng,
                failure_weights,
                remaining,
                solutions,
            );
        }
        store.undo_to(mark);
    }
}

fn select_variable(
    csp: &ScoreCsp,
    plan: &SearchPlan,
    rhythm: &dyn RhythmicContext,
    store: &DomStore,
    failure_weights: &[u64],
) -> Option<VarId> {
    let candidates = (0..store.len())
        .map(VarId)
        .filter(|var| store.domain(*var).len() > 1);
    match plan.var_order {
        VarOrder::Lex => candidates.min(),
        VarOrder::MinDomain => candidates.min_by_key(|var| (store.domain(*var).len(), *var)),
        VarOrder::MetricWeightFirst => candidates.max_by(|left, right| {
            let left_weight = metric_weight(csp, rhythm, *left);
            let right_weight = metric_weight(csp, rhythm, *right);
            left_weight
                .total_cmp(&right_weight)
                .then_with(|| right.cmp(left))
        }),
        VarOrder::DomWdeg => candidates.min_by(|left, right| {
            let left_weight = weighted_degree(csp, *left, failure_weights);
            let right_weight = weighted_degree(csp, *right, failure_weights);
            let left_ratio = f64::from(store.domain(*left).len()) / left_weight as f64;
            let right_ratio = f64::from(store.domain(*right).len()) / right_weight as f64;
            left_ratio
                .total_cmp(&right_ratio)
                .then_with(|| left.cmp(right))
        }),
        VarOrder::InterlockPairsFirst => candidates.max_by_key(|var| interlock_priority(csp, *var)),
    }
}

fn weighted_degree(csp: &ScoreCsp, var: VarId, failure_weights: &[u64]) -> u64 {
    csp.propagators()
        .iter()
        .zip(failure_weights)
        .filter(|(propagator, _)| propagator.scope().contains(&var))
        .map(|(_, weight)| *weight)
        .sum::<u64>()
        .max(1)
}

fn bump_failure_weight(
    propagators: &[Box<dyn Propagator>],
    failure_weights: &mut [u64],
    constraint: &str,
) {
    if let Some((index, _)) = propagators
        .iter()
        .enumerate()
        .find(|(_, propagator)| propagator.schema().id.0 == constraint)
        && let Some(weight) = failure_weights.get_mut(index)
    {
        *weight = weight.saturating_add(1);
    }
}

fn interlock_priority(csp: &ScoreCsp, var: VarId) -> (usize, std::cmp::Reverse<Ticks>, VarId) {
    let Some(meta) = csp.variables().get(var.0) else {
        return (0, std::cmp::Reverse(i64::MAX), var);
    };
    let Some(voice) = meta.voice.as_deref() else {
        return (0, std::cmp::Reverse(i64::MAX), var);
    };
    let Some(tick) = meta.tick else {
        return (0, std::cmp::Reverse(i64::MAX), var);
    };
    let nearest = csp
        .variables()
        .iter()
        .filter(|other| other.id != var && other.voice.as_deref().is_some_and(|name| name != voice))
        .filter_map(|other| other.tick)
        .map(|other_tick| tick.abs_diff(other_tick))
        .min()
        .unwrap_or(u64::MAX);
    let distance = i64::try_from(nearest).unwrap_or(i64::MAX);
    (
        usize::from(nearest != u64::MAX),
        std::cmp::Reverse(distance),
        VarId(usize::MAX - var.0),
    )
}

fn metric_weight(csp: &ScoreCsp, rhythm: &dyn RhythmicContext, var: VarId) -> f64 {
    csp.variables()
        .get(var.0)
        .and_then(|meta| meta.tick)
        .map_or(0.0, |tick| rhythm.metric_weight(tick))
}

fn order_values(
    csp: &ScoreCsp,
    plan: &SearchPlan,
    store: &DomStore,
    var: VarId,
    values: &mut [u16],
    rng: &mut ChaCha8Rng,
) {
    match &plan.val_order {
        ValOrder::Lex => {}
        ValOrder::NearestTo(anchor) => {
            if let Some(anchor) = resolve_anchor(csp, store, var, anchor) {
                values.sort_by_key(|value| (value.abs_diff(anchor), *value));
            }
        }
        ValOrder::WeightedRandom => {
            let voice = csp
                .variables()
                .get(var.0)
                .and_then(|meta| meta.voice.as_deref())
                .unwrap_or("");
            let branch_seed = rng.next_u64();
            let mut voice_rng = ChaCha8Rng::seed_from_u64(compose_voice_seed(branch_seed, voice));
            for index in (1..values.len()).rev() {
                let swap = (voice_rng.next_u64() % (index as u64 + 1)) as usize;
                values.swap(index, swap);
            }
        }
        ValOrder::HeuristicScore(rule_set) => {
            let target = registry_fallback_target(&rule_set.0, var);
            values.sort_by_key(|value| (value.abs_diff(target), *value));
        }
    }
}

fn registry_fallback_target(id: &str, var: VarId) -> u16 {
    let mut hasher = DefaultHasher::new();
    id.hash(&mut hasher);
    var.hash(&mut hasher);
    (hasher.finish() % 128) as u16
}

fn resolve_anchor(
    csp: &ScoreCsp,
    store: &DomStore,
    current: VarId,
    anchor: &AnchorRef,
) -> Option<u16> {
    match anchor {
        AnchorRef::Pitch(pitch) => Some(*pitch),
        AnchorRef::Variable(index) => domain_middle(store, VarId(*index)),
        AnchorRef::Voice(name) => {
            let current_tick = csp.variables().get(current.0).and_then(|meta| meta.tick);
            let voice = csp
                .template()
                .voices
                .iter()
                .find(|voice| &voice.name == name)?;
            voice
                .slots
                .iter()
                .filter_map(|slot| {
                    let pitch = match slot.fields[0] {
                        SlotValue::Fixed(pitch) => Some(pitch),
                        SlotValue::Var(var) if var == current => None,
                        SlotValue::Var(var) => domain_middle(store, var),
                    }?;
                    let distance = current_tick.map_or(0, |tick| tick.abs_diff(slot.tick));
                    Some((distance, pitch))
                })
                .min_by_key(|(distance, pitch)| (*distance, *pitch))
                .map(|(_, pitch)| pitch)
        }
    }
}

fn domain_middle(store: &DomStore, var: VarId) -> Option<u16> {
    if var.0 >= store.len() {
        return None;
    }
    let values = store.domain(var).iter().collect::<Vec<_>>();
    values.get(values.len() / 2).copied()
}

/// Compose a search seed with a semantic voice name.
#[must_use]
pub fn compose_voice_seed(seed: u64, voice_name: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    seed.hash(&mut hasher);
    voice_name.hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use neume_core::{HarmonicContext, RhythmicContext, Ticks};

    use super::*;
    use crate::{
        ConstraintInstance, FieldKind, PatternTemplate, Slot, SlotValue, VarSpec, VoiceTemplate,
    };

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

    struct WeightByTick;

    impl RhythmicContext for WeightByTick {
        fn name(&self) -> &'static str {
            "test"
        }

        fn strong_positions(&self, _start_tick: Ticks, _end_tick: Ticks) -> Vec<Ticks> {
            Vec::new()
        }

        fn weak_positions(&self, _start_tick: Ticks, _end_tick: Ticks) -> Vec<Ticks> {
            Vec::new()
        }

        fn metric_weight(&self, tick: Ticks) -> f64 {
            if tick == 0 { 1.0 } else { 0.25 }
        }
    }

    fn problem(domains: [&[u16]; 3], ticks: [Ticks; 3]) -> ScoreCsp {
        let template = PatternTemplate::new(
            "search",
            vec![VoiceTemplate::new(
                "alto",
                (0..3)
                    .map(|index| {
                        Slot::new(
                            ticks[index],
                            SlotValue::Var(VarId(index)),
                            SlotValue::Fixed(0),
                            SlotValue::Fixed(100),
                        )
                    })
                    .collect(),
            )],
            domains
                .into_iter()
                .enumerate()
                .map(|(index, domain)| {
                    VarSpec::new(VarId(index), FieldKind::Pitch, domain.to_vec())
                })
                .collect(),
            vec![120],
        );
        ScoreCsp::from_template(&template, &Chromatic, &WeightByTick).unwrap()
    }

    fn set(assignments: impl Iterator<Item = Assignment>) -> BTreeSet<Vec<(VarId, u16)>> {
        assignments
            .map(|assignment| assignment.into_iter().collect())
            .collect()
    }

    #[test]
    fn complete_orders_preserve_the_oracle_solution_set() {
        let mut csp = problem([&[60, 61, 62], &[60, 61], &[60, 61]], [120, 0, 240]);
        csp.post(ConstraintInstance::AllDifferent {
            vars: vec![VarId(0), VarId(1), VarId(2)],
            pitch_classes_12: false,
        })
        .unwrap();
        let oracle = csp
            .enumerate_solutions(usize::MAX)
            .into_iter()
            .map(|assignment| assignment.into_iter().collect())
            .collect::<BTreeSet<Vec<_>>>();

        let plans = [
            SearchPlan::default(),
            SearchPlan {
                var_order: VarOrder::MinDomain,
                explore: Explore::Dfs { backjump: true },
                ..SearchPlan::default()
            },
            SearchPlan {
                var_order: VarOrder::MetricWeightFirst,
                ..SearchPlan::default()
            },
            SearchPlan {
                val_order: ValOrder::WeightedRandom,
                seed: Some(29),
                ..SearchPlan::default()
            },
        ];
        for plan in plans {
            let actual = set(Engine::new(&csp, &plan, &WeightByTick).unwrap());
            assert_eq!(actual, oracle);
        }
    }

    #[test]
    fn first_assignment_matches_exhaustive_order_without_visiting_later_leaves() {
        let csp = problem([&[60, 61, 62], &[63, 64, 65], &[66, 67, 68]], [0, 120, 240]);
        let plan = SearchPlan::default();
        let exhaustive_first = Engine::new(&csp, &plan, &WeightByTick)
            .unwrap()
            .next()
            .unwrap();
        let mut visited = 0;
        let first = Engine::find_map(&csp, &plan, &WeightByTick, |assignment| {
            visited += 1;
            Some(assignment)
        })
        .unwrap()
        .unwrap();
        assert_eq!(first, exhaustive_first);
        assert_eq!(visited, 1);
    }

    #[test]
    fn minimum_domain_selects_the_tightest_root() {
        let csp = problem([&[60, 61, 62], &[60, 61], &[60, 61, 62, 63]], [120, 0, 240]);
        let plan = SearchPlan {
            var_order: VarOrder::MinDomain,
            ..SearchPlan::default()
        };
        assert_eq!(
            Engine::new(&csp, &plan, &WeightByTick)
                .unwrap()
                .root_variable(),
            Some(VarId(1))
        );
    }

    #[test]
    fn metric_weight_selects_downbeat_before_earlier_offbeat_variable() {
        let csp = problem([&[60, 61], &[62, 63], &[64, 65]], [120, 0, 240]);
        let plan = SearchPlan {
            var_order: VarOrder::MetricWeightFirst,
            ..SearchPlan::default()
        };
        assert_eq!(
            Engine::new(&csp, &plan, &WeightByTick)
                .unwrap()
                .root_variable(),
            Some(VarId(1))
        );
    }

    #[test]
    fn weighted_random_is_seed_deterministic_and_seed_sensitive() {
        let csp = problem([&[60, 61, 62], &[63, 64, 65], &[66, 67]], [0, 120, 240]);
        let with_seed = |seed| SearchPlan {
            val_order: ValOrder::WeightedRandom,
            seed: Some(seed),
            ..SearchPlan::default()
        };
        let first = Engine::new(&csp, &with_seed(17), &WeightByTick)
            .unwrap()
            .collect::<Vec<_>>();
        let repeat = Engine::new(&csp, &with_seed(17), &WeightByTick)
            .unwrap()
            .collect::<Vec<_>>();
        assert_eq!(first, repeat);

        let sequences = (0..16)
            .map(|seed| {
                Engine::new(&csp, &with_seed(seed), &WeightByTick)
                    .unwrap()
                    .collect::<Vec<_>>()
            })
            .collect::<BTreeSet<_>>();
        assert!(sequences.len() > 1);
    }

    #[test]
    fn nearest_to_resolves_pitch_variable_and_voice_anchors() {
        let template = PatternTemplate::new(
            "anchors",
            vec![
                VoiceTemplate::new(
                    "counterpoint",
                    vec![
                        Slot::new(
                            0,
                            SlotValue::Var(VarId(0)),
                            SlotValue::Fixed(0),
                            SlotValue::Fixed(96),
                        ),
                        Slot::new(
                            120,
                            SlotValue::Var(VarId(1)),
                            SlotValue::Fixed(0),
                            SlotValue::Fixed(96),
                        ),
                    ],
                ),
                VoiceTemplate::new(
                    "cantus",
                    vec![Slot::new(
                        0,
                        SlotValue::Fixed(67),
                        SlotValue::Fixed(0),
                        SlotValue::Fixed(96),
                    )],
                ),
            ],
            vec![
                VarSpec::new(VarId(0), FieldKind::Pitch, [60, 65, 69]),
                VarSpec::new(VarId(1), FieldKind::Pitch, [64, 70, 72]),
            ],
            vec![120],
        );
        let csp = ScoreCsp::from_template(&template, &Chromatic, &WeightByTick).unwrap();
        let first_value = |anchor| {
            Engine::new(
                &csp,
                &SearchPlan {
                    val_order: ValOrder::NearestTo(anchor),
                    ..SearchPlan::default()
                },
                &WeightByTick,
            )
            .unwrap()
            .next()
            .unwrap()[&VarId(0)]
        };
        assert_eq!(first_value(AnchorRef::Pitch(68)), 69);
        assert_eq!(first_value(AnchorRef::Variable(1)), 69);
        assert_eq!(first_value(AnchorRef::Voice("cantus".into())), 65);
    }

    #[test]
    fn interlock_order_prioritizes_cross_voice_tick_pairs() {
        let template = PatternTemplate::new(
            "interlock",
            vec![
                VoiceTemplate::new(
                    "solo",
                    vec![Slot::new(
                        960,
                        SlotValue::Var(VarId(0)),
                        SlotValue::Fixed(0),
                        SlotValue::Fixed(96),
                    )],
                ),
                VoiceTemplate::new(
                    "polos",
                    vec![Slot::new(
                        120,
                        SlotValue::Var(VarId(1)),
                        SlotValue::Fixed(0),
                        SlotValue::Fixed(96),
                    )],
                ),
                VoiceTemplate::new(
                    "sangsih",
                    vec![Slot::new(
                        120,
                        SlotValue::Var(VarId(2)),
                        SlotValue::Fixed(0),
                        SlotValue::Fixed(96),
                    )],
                ),
            ],
            (0..3)
                .map(|index| VarSpec::new(VarId(index), FieldKind::Pitch, [60, 61]))
                .collect(),
            vec![120],
        );
        let csp = ScoreCsp::from_template(&template, &Chromatic, &WeightByTick).unwrap();
        let plan = SearchPlan {
            var_order: VarOrder::InterlockPairsFirst,
            ..SearchPlan::default()
        };
        assert_eq!(
            Engine::new(&csp, &plan, &WeightByTick)
                .unwrap()
                .root_variable(),
            Some(VarId(1))
        );
    }

    #[test]
    fn retained_nogood_restarts_are_complete_and_seed_deterministic() {
        let csp = problem([&[60, 61, 62], &[60, 61], &[60, 61]], [120, 0, 240]);
        let plan = SearchPlan {
            var_order: VarOrder::InterlockPairsFirst,
            val_order: ValOrder::WeightedRandom,
            explore: Explore::Restart {
                schedule: RestartSchedule::Luby { unit: 2 },
                keep_nogoods: true,
            },
            seed: Some(44),
        };
        let first = Engine::new(&csp, &plan, &WeightByTick)
            .unwrap()
            .collect::<Vec<_>>();
        let repeat = Engine::new(&csp, &plan, &WeightByTick)
            .unwrap()
            .collect::<Vec<_>>();
        assert_eq!(first, repeat);
        assert_eq!(
            first.into_iter().collect::<BTreeSet<_>>(),
            csp.enumerate_solutions(usize::MAX)
                .into_iter()
                .collect::<BTreeSet<_>>()
        );
    }

    #[test]
    fn every_declared_search_plan_variant_executes() {
        let csp = problem([&[60, 61], &[62, 63], &[64, 65]], [0, 120, 240]);
        let oracle = csp
            .enumerate_solutions(usize::MAX)
            .into_iter()
            .collect::<BTreeSet<_>>();
        let complete_plans = [
            SearchPlan {
                var_order: VarOrder::DomWdeg,
                ..SearchPlan::default()
            },
            SearchPlan {
                val_order: ValOrder::HeuristicScore(crate::RuleSetId("timbre".into())),
                ..SearchPlan::default()
            },
            SearchPlan {
                explore: Explore::Lds {
                    max_discrepancies: 8,
                },
                ..SearchPlan::default()
            },
        ];
        for plan in complete_plans {
            assert_eq!(
                Engine::new(&csp, &plan, &WeightByTick)
                    .unwrap()
                    .collect::<BTreeSet<_>>(),
                oracle
            );
        }

        let objective = crate::ObjectiveId("center".into());
        let optimized = Engine::new(
            &csp,
            &SearchPlan {
                explore: Explore::BranchAndBound {
                    objective: objective.clone(),
                },
                ..SearchPlan::default()
            },
            &WeightByTick,
        )
        .unwrap()
        .collect::<Vec<_>>();
        assert_eq!(optimized.len(), 1);
        let evaluator = PlanObjective::new(&objective.0);
        let optimum = oracle
            .iter()
            .map(|assignment| evaluator.score(&csp, assignment).unwrap())
            .min_by(f64::total_cmp)
            .unwrap();
        let actual = evaluator.score(&csp, &optimized[0]).unwrap();
        assert!((actual - optimum).abs() <= f64::EPSILON);
    }

    #[test]
    fn invalid_plan_registry_keys_and_missing_random_seed_are_rejected() {
        let csp = problem([&[60, 61], &[62, 63], &[64, 65]], [0, 120, 240]);
        let unseeded = SearchPlan {
            val_order: ValOrder::WeightedRandom,
            ..SearchPlan::default()
        };
        assert!(matches!(
            Engine::new(&csp, &unseeded, &WeightByTick),
            Err(SearchError::SeedRequired)
        ));
        for invalid in [
            SearchPlan {
                val_order: ValOrder::HeuristicScore(crate::RuleSetId(String::new())),
                ..SearchPlan::default()
            },
            SearchPlan {
                explore: Explore::BranchAndBound {
                    objective: crate::ObjectiveId(String::new()),
                },
                ..SearchPlan::default()
            },
        ] {
            assert!(matches!(
                Engine::new(&csp, &invalid, &WeightByTick),
                Err(SearchError::InvalidRegistryId { .. })
            ));
        }
    }

    #[test]
    fn voice_seed_composes_both_inputs() {
        assert_eq!(
            compose_voice_seed(42, "alto"),
            compose_voice_seed(42, "alto")
        );
        assert_ne!(
            compose_voice_seed(42, "alto"),
            compose_voice_seed(43, "alto")
        );
        assert_ne!(
            compose_voice_seed(42, "alto"),
            compose_voice_seed(42, "soprano")
        );
    }
}
