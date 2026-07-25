//! Bounded background search with an atomically published audible incumbent.
//!
//! The worker explores a finite-domain tree in small node slices. Readers
//! observe complete certified assignments through [`QueryPattern`], while an
//! atomic frozen-prefix state prevents later search or edits from changing
//! values that have already become audible.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use arc_swap::ArcSwap;
use crossbeam_channel::{Receiver, Sender, TryRecvError, unbounded};
use neume_core::{MidiEvent, Pattern, QueryPattern, RhythmicContext, Ticks, TimePattern};
use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};

use crate::csp::{Assignment, ConstraintInstance, PostError, ScoreCsp};
use crate::domain::{Dom, DomStore, VarId};
use crate::plan::{Explore, SearchPlan, ValOrder, VarOrder};
use crate::propagate::{
    AllDifferent, Element, LinearInterval, PropOutcome, Propagator, TableWindow, propagate_fixpoint,
};

const NODES_PER_SLICE: usize = 256;
const IDLE_WAIT: Duration = Duration::from_millis(2);
type AssignmentScorer = dyn Fn(&ScoreCsp, &Assignment) -> f64 + Send + Sync;

/// Stable identifier for a constraint posted into a running solver.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ConstraintId(pub u64);

/// A scoring function used to choose improving incumbents.
///
/// Scores are minimized. The closure receives the source problem so adapters
/// can realize an assignment and run feature extractors without duplicating
/// the template.
#[derive(Clone)]
pub struct AnytimeObjective {
    name: String,
    score: Arc<AssignmentScorer>,
}

impl AnytimeObjective {
    /// Construct a named objective from a total assignment scorer.
    pub fn new<F>(name: impl Into<String>, score: F) -> Self
    where
        F: Fn(&ScoreCsp, &Assignment) -> f64 + Send + Sync + 'static,
    {
        Self {
            name: name.into(),
            score: Arc::new(score),
        }
    }

    /// Registry-facing objective name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    fn evaluate(&self, csp: &ScoreCsp, assignment: &Assignment) -> f64 {
        let value = (self.score)(csp, assignment);
        if value.is_finite() {
            value
        } else {
            f64::INFINITY
        }
    }
}

impl fmt::Debug for AnytimeObjective {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AnytimeObjective")
            .field("name", &self.name)
            .field("score", &"<closure>")
            .finish()
    }
}

/// A live change to the solver's hard constraints or objective.
pub enum Edit {
    /// Add or replace one identified hard constraint.
    Post(ConstraintId, ConstraintInstance),
    /// Remove one previously posted hard constraint.
    Retract(ConstraintId),
    /// Replace the incumbent scorer. `None` restores first-solution mode.
    Retarget(Option<AnytimeObjective>),
}

impl fmt::Debug for Edit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Post(id, _) => formatter.debug_tuple("Post").field(id).finish(),
            Self::Retract(id) => formatter.debug_tuple("Retract").field(id).finish(),
            Self::Retarget(objective) => {
                formatter.debug_tuple("Retarget").field(objective).finish()
            }
        }
    }
}

/// Construction, edit, or worker failure.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
pub enum AnytimeError {
    /// A search-plan interpreter required by this worker is unavailable.
    #[error("anytime search does not support {0}")]
    UnsupportedPlan(String),
    /// A posted constraint was malformed or immediately inconsistent.
    #[error("edit rejected: {0}")]
    InvalidEdit(String),
    /// Commit horizon is shorter than the greatest possible event extent.
    #[error(
        "commit horizon {commit_horizon} is shorter than maximum event extent {max_event_extent}"
    )]
    UnsafeCommitHorizon {
        /// Requested horizon.
        commit_horizon: Ticks,
        /// Longest duration in the template.
        max_event_extent: Ticks,
    },
    /// Worker command channel has closed.
    #[error("anytime worker is no longer running")]
    WorkerStopped,
}

/// One complete, certified best-so-far result.
#[derive(Clone, Debug)]
pub struct PublishedIncumbent {
    assignment: Arc<Assignment>,
    pattern: Arc<Pattern<MidiEvent>>,
    score: f64,
    revision: u64,
}

impl PublishedIncumbent {
    /// Complete finite-domain assignment.
    #[must_use]
    pub fn assignment(&self) -> &Arc<Assignment> {
        &self.assignment
    }

    /// Realized multi-voice event pattern.
    #[must_use]
    pub fn pattern(&self) -> &Arc<Pattern<MidiEvent>> {
        &self.pattern
    }

    /// Objective value, or zero in first-solution mode.
    #[must_use]
    pub const fn score(&self) -> f64 {
        self.score
    }

    /// Hard-constraint/objective revision under which this result was found.
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }
}

#[derive(Clone, Debug)]
struct PublishedState {
    incumbent: Option<Arc<PublishedIncumbent>>,
    frozen_up_to: Ticks,
    frozen_values: Assignment,
    observed_to: Ticks,
    muted_from: Option<Ticks>,
    revision: u64,
}

impl Default for PublishedState {
    fn default() -> Self {
        Self {
            incumbent: None,
            frozen_up_to: Ticks::MIN,
            frozen_values: Assignment::new(),
            observed_to: Ticks::MIN,
            muted_from: None,
            revision: 0,
        }
    }
}

enum WorkerCommand {
    Edit { fire_at: Ticks, edit: Edit },
}

struct ScheduledEdit {
    fire_at: Ticks,
    sequence: u64,
    edit: Edit,
}

/// Owned anytime problem ready to start its worker.
pub struct AnytimeSolver {
    csp: ScoreCsp,
    plan: SearchPlan,
    rhythm: Arc<dyn RhythmicContext + Send + Sync>,
    objective: Option<AnytimeObjective>,
}

impl AnytimeSolver {
    /// Construct a background solver using an FCS-02 search plan.
    pub fn new(
        csp: ScoreCsp,
        plan: SearchPlan,
        rhythm: Arc<dyn RhythmicContext + Send + Sync>,
    ) -> Result<Self, AnytimeError> {
        validate_plan(&plan)?;
        Ok(Self {
            csp,
            plan,
            rhythm,
            objective: None,
        })
    }

    /// Set the initial best-so-far scorer.
    #[must_use]
    pub fn with_objective(mut self, objective: AnytimeObjective) -> Self {
        self.objective = Some(objective);
        self
    }

    /// Start the bounded worker thread.
    #[must_use]
    pub fn spawn(self) -> AnytimeHandle {
        let state = Arc::new(ArcSwap::from_pointee(PublishedState::default()));
        let frozen = Arc::new(AtomicI64::new(Ticks::MIN));
        let observed = Arc::new(AtomicI64::new(Ticks::MIN));
        let error = Arc::new(Mutex::new(None));
        let (commands, receiver) = unbounded();
        let variable_ticks = variable_ticks(self.csp.template());
        let max_event_extent = self
            .csp
            .template()
            .duration_table
            .iter()
            .copied()
            .max()
            .unwrap_or(0)
            .max(0);
        let grid_step = grid_step(self.csp.template());

        let worker_state = Arc::clone(&state);
        let worker_frozen = Arc::clone(&frozen);
        let worker_observed = Arc::clone(&observed);
        let worker_error = Arc::clone(&error);
        thread::Builder::new()
            .name("neume-anytime-solver".into())
            .spawn(move || {
                run_worker(
                    self,
                    &receiver,
                    &worker_state,
                    &worker_frozen,
                    &worker_observed,
                    &variable_ticks,
                    &worker_error,
                );
            })
            .expect("operating system rejected anytime solver thread");

        AnytimeHandle {
            state,
            frozen,
            observed,
            commands,
            error,
            max_event_extent,
            grid_step,
        }
    }
}

/// Cloneable control and observation surface for an anytime worker.
#[derive(Clone)]
pub struct AnytimeHandle {
    state: Arc<ArcSwap<PublishedState>>,
    frozen: Arc<AtomicI64>,
    observed: Arc<AtomicI64>,
    commands: Sender<WorkerCommand>,
    error: Arc<Mutex<Option<AnytimeError>>>,
    max_event_extent: Ticks,
    grid_step: Ticks,
}

impl AnytimeHandle {
    /// Current complete incumbent, if search has published one.
    #[must_use]
    pub fn incumbent(&self) -> Option<Arc<PublishedIncumbent>> {
        self.state.load().incumbent.clone()
    }

    /// Monotone committed prefix boundary.
    #[must_use]
    pub fn frozen_up_to(&self) -> Ticks {
        self.frozen.load(Ordering::Acquire)
    }

    /// Most recent asynchronous edit error.
    #[must_use]
    pub fn last_error(&self) -> Option<AnytimeError> {
        self.error
            .lock()
            .expect("anytime error mutex poisoned")
            .clone()
    }

    /// Apply an edit as soon as the worker observes it.
    pub fn edit(&self, edit: Edit) -> Result<(), AnytimeError> {
        let fire_at = self.observed.load(Ordering::Acquire);
        self.edit_at(fire_at, edit)
    }

    /// Schedule an edit for an absolute launch boundary.
    ///
    /// At `fire_at`, stale incumbents are muted until a result satisfying the
    /// new revision has been published. This keeps the boundary sound even
    /// when the worker needs several node slices to find that result.
    pub fn edit_at(&self, fire_at: Ticks, edit: Edit) -> Result<(), AnytimeError> {
        self.state.rcu(|current| {
            let mut next = (**current).clone();
            next.muted_from = Some(
                next.muted_from
                    .map_or(fire_at, |pending| pending.min(fire_at)),
            );
            Arc::new(next)
        });
        self.commands
            .send(WorkerCommand::Edit { fire_at, edit })
            .map_err(|_| AnytimeError::WorkerStopped)
    }

    /// Build the random-access audible observation.
    ///
    /// # Errors
    ///
    /// Rejects horizons shorter than the longest event extent. That rule
    /// guarantees that every scheduled note-off belongs to the frozen prefix.
    pub fn query(&self, commit_horizon: Ticks) -> Result<QueryPattern<MidiEvent>, AnytimeError> {
        if commit_horizon < self.max_event_extent {
            return Err(AnytimeError::UnsafeCommitHorizon {
                commit_horizon,
                max_event_extent: self.max_event_extent,
            });
        }
        let state = Arc::clone(&self.state);
        let frozen = Arc::clone(&self.frozen);
        let observed = Arc::clone(&self.observed);
        Ok(QueryPattern::from_query(
            move |span| {
                let freeze_to = span.start.saturating_add(commit_horizon).max(span.end);
                frozen.fetch_max(freeze_to, Ordering::AcqRel);
                observed.fetch_max(span.start, Ordering::Release);

                let snapshot = state.load();
                if snapshot
                    .muted_from
                    .is_some_and(|fire_at| span.start >= fire_at)
                {
                    return Vec::new();
                }
                let audible_end = snapshot
                    .muted_from
                    .filter(|fire_at| *fire_at < span.end)
                    .unwrap_or(span.end);
                snapshot
                    .incumbent
                    .as_ref()
                    .map_or_else(Vec::new, |incumbent| {
                        incumbent
                            .pattern
                            .events()
                            .iter()
                            .filter(|event| {
                                span.contains(event.start_tick())
                                    && event.start_tick() < audible_end
                            })
                            .copied()
                            .collect()
                    })
            },
            None,
        ))
    }

    /// Build the existing coalgebraic stream surface at the template grid.
    ///
    /// # Errors
    ///
    /// Returns the same horizon diagnostic as [`Self::query`].
    pub fn stream(&self, commit_horizon: Ticks) -> Result<TimePattern<MidiEvent>, AnytimeError> {
        Ok(self.query(commit_horizon)?.into_stream(self.grid_step))
    }
}

fn run_worker(
    solver: AnytimeSolver,
    receiver: &Receiver<WorkerCommand>,
    state: &Arc<ArcSwap<PublishedState>>,
    frozen: &Arc<AtomicI64>,
    observed: &Arc<AtomicI64>,
    variable_ticks: &[(VarId, Ticks)],
    error: &Arc<Mutex<Option<AnytimeError>>>,
) {
    let AnytimeSolver {
        csp,
        plan,
        rhythm,
        mut objective,
    } = solver;
    let mut active: BTreeMap<ConstraintId, Arc<dyn Propagator>> = BTreeMap::new();
    let mut pending = Vec::<ScheduledEdit>::new();
    let mut sequence = 0_u64;
    let mut frontier = SearchFrontier::new(&csp, &plan);

    loop {
        let mut disconnected = false;
        loop {
            match receiver.try_recv() {
                Ok(WorkerCommand::Edit { fire_at, edit }) => {
                    pending.push(ScheduledEdit {
                        fire_at,
                        sequence,
                        edit,
                    });
                    sequence = sequence.wrapping_add(1);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    disconnected = true;
                    break;
                }
            }
        }

        reconcile_observation(state, frozen, observed, variable_ticks);
        pending.sort_by_key(|scheduled| (scheduled.fire_at, scheduled.sequence));
        let observed_to = observed.load(Ordering::Acquire);
        let due = pending.partition_point(|scheduled| scheduled.fire_at <= observed_to);
        let due_edits = pending.drain(..due).collect::<Vec<_>>();
        if !due_edits.is_empty() {
            for scheduled in due_edits {
                if let Err(edit_error) =
                    apply_edit(&csp, scheduled.edit, &mut active, &mut objective)
                {
                    *error.lock().expect("anytime error mutex poisoned") = Some(edit_error);
                }
            }
            restart_revision(
                &csp,
                &plan,
                &active,
                objective.as_ref(),
                state,
                &mut frontier,
            );
        }
        update_pending_boundary(state, &pending);

        let snapshot = state.load_full();
        let frozen_values = snapshot.frozen_values.clone();
        let revision = snapshot.revision;
        drop(snapshot);

        let mut visited = 0;
        while visited < NODES_PER_SLICE {
            visited += 1;
            match frontier.step(&csp, &plan, rhythm.as_ref(), &active, &frozen_values) {
                SearchStep::Candidate(candidate) => {
                    if csp.certify(&candidate).is_empty()
                        && active
                            .values()
                            .all(|constraint| constraint.is_satisfied(&candidate))
                    {
                        let score = objective
                            .as_ref()
                            .map_or(0.0, |target| target.evaluate(&csp, &candidate));
                        publish_candidate(
                            &csp,
                            &candidate,
                            score,
                            revision,
                            state,
                            frozen.load(Ordering::Acquire),
                            variable_ticks,
                        );
                    }
                }
                SearchStep::Progress => {}
                SearchStep::Exhausted => break,
            }
        }

        if disconnected {
            break;
        }
        if frontier.is_exhausted() {
            match receiver.recv_timeout(IDLE_WAIT) {
                Ok(WorkerCommand::Edit { fire_at, edit }) => {
                    pending.push(ScheduledEdit {
                        fire_at,
                        sequence,
                        edit,
                    });
                    sequence = sequence.wrapping_add(1);
                }
                Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
                Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
            }
        } else {
            thread::yield_now();
        }
    }
}

fn reconcile_observation(
    state: &Arc<ArcSwap<PublishedState>>,
    frozen: &AtomicI64,
    observed: &AtomicI64,
    variable_ticks: &[(VarId, Ticks)],
) {
    let requested_frozen = frozen.load(Ordering::Acquire);
    let requested_observed = observed.load(Ordering::Acquire);
    state.rcu(|current| {
        let needs_boundary =
            current.frozen_up_to < requested_frozen || current.observed_to < requested_observed;
        let needs_values = current.incumbent.as_ref().is_some_and(|incumbent| {
            variable_ticks.iter().any(|(var, tick)| {
                *tick < requested_frozen
                    && !current.frozen_values.contains_key(var)
                    && incumbent.assignment.contains_key(var)
            })
        });
        if !needs_boundary && !needs_values {
            return Arc::clone(current);
        }

        let mut next = (**current).clone();
        next.frozen_up_to = next.frozen_up_to.max(requested_frozen);
        next.observed_to = next.observed_to.max(requested_observed);
        if let Some(incumbent) = &current.incumbent {
            capture_frozen_values(
                &mut next.frozen_values,
                &incumbent.assignment,
                requested_frozen,
                variable_ticks,
            );
        }
        Arc::new(next)
    });
}

fn capture_frozen_values(
    frozen_values: &mut Assignment,
    assignment: &Assignment,
    frozen_up_to: Ticks,
    variable_ticks: &[(VarId, Ticks)],
) {
    for (var, tick) in variable_ticks {
        if *tick < frozen_up_to
            && !frozen_values.contains_key(var)
            && let Some(value) = assignment.get(var)
        {
            frozen_values.insert(*var, *value);
        }
    }
}

fn apply_edit(
    csp: &ScoreCsp,
    edit: Edit,
    active: &mut BTreeMap<ConstraintId, Arc<dyn Propagator>>,
    objective: &mut Option<AnytimeObjective>,
) -> Result<(), AnytimeError> {
    match edit {
        Edit::Post(id, constraint) => {
            let propagator = compile_constraint(csp, constraint)
                .map_err(|err| AnytimeError::InvalidEdit(err.to_string()))?;
            active.insert(id, propagator);
        }
        Edit::Retract(id) => {
            active.remove(&id);
        }
        Edit::Retarget(target) => *objective = target,
    }
    Ok(())
}

fn restart_revision(
    csp: &ScoreCsp,
    plan: &SearchPlan,
    active: &BTreeMap<ConstraintId, Arc<dyn Propagator>>,
    objective: Option<&AnytimeObjective>,
    state: &Arc<ArcSwap<PublishedState>>,
    frontier: &mut SearchFrontier,
) {
    state.rcu(|current| {
        let mut next = (**current).clone();
        next.revision = next.revision.wrapping_add(1);
        next.incumbent = current.incumbent.as_ref().and_then(|incumbent| {
            assignment_matches(&incumbent.assignment, &current.frozen_values)
                .then_some(())
                .filter(|()| {
                    active
                        .values()
                        .all(|constraint| constraint.is_satisfied(&incumbent.assignment))
                })
                .map(|()| {
                    Arc::new(PublishedIncumbent {
                        assignment: Arc::clone(&incumbent.assignment),
                        pattern: Arc::clone(&incumbent.pattern),
                        score: objective
                            .map_or(0.0, |target| target.evaluate(csp, &incumbent.assignment)),
                        revision: next.revision,
                    })
                })
        });
        Arc::new(next)
    });
    *frontier = SearchFrontier::new(csp, plan);
}

fn update_pending_boundary(state: &Arc<ArcSwap<PublishedState>>, pending: &[ScheduledEdit]) {
    let next_boundary = pending.iter().map(|scheduled| scheduled.fire_at).min();
    state.rcu(|current| {
        let mut next = (**current).clone();
        next.muted_from = next_boundary;
        Arc::new(next)
    });
}

fn publish_candidate(
    csp: &ScoreCsp,
    assignment: &Assignment,
    score: f64,
    revision: u64,
    state: &Arc<ArcSwap<PublishedState>>,
    requested_frozen: Ticks,
    variable_ticks: &[(VarId, Ticks)],
) {
    state.rcu(|current| {
        let mut required = current.frozen_values.clone();
        if let Some(audible) = &current.incumbent {
            capture_frozen_values(
                &mut required,
                &audible.assignment,
                requested_frozen,
                variable_ticks,
            );
        }
        if current.revision != revision
            || !assignment_matches(assignment, &required)
            || current
                .incumbent
                .as_ref()
                .is_some_and(|incumbent| incumbent.score <= score)
        {
            return Arc::clone(current);
        }
        capture_frozen_values(&mut required, assignment, requested_frozen, variable_ticks);
        Arc::new(PublishedState {
            incumbent: Some(Arc::new(PublishedIncumbent {
                pattern: Arc::new(csp.realize(assignment)),
                assignment: Arc::new(assignment.clone()),
                score,
                revision,
            })),
            frozen_up_to: current.frozen_up_to.max(requested_frozen),
            frozen_values: required,
            observed_to: current.observed_to,
            muted_from: current.muted_from,
            revision: current.revision,
        })
    });
}

fn assignment_matches(assignment: &Assignment, required: &Assignment) -> bool {
    required
        .iter()
        .all(|(var, value)| assignment.get(var) == Some(value))
}

struct SearchFrontier {
    stack: Vec<DomStore>,
    rng: ChaCha8Rng,
}

enum SearchStep {
    Candidate(Assignment),
    Progress,
    Exhausted,
}

impl SearchFrontier {
    fn new(csp: &ScoreCsp, plan: &SearchPlan) -> Self {
        Self {
            stack: vec![csp.domains().clone()],
            rng: ChaCha8Rng::seed_from_u64(plan.seed.unwrap_or_default()),
        }
    }

    fn is_exhausted(&self) -> bool {
        self.stack.is_empty()
    }

    fn step(
        &mut self,
        csp: &ScoreCsp,
        plan: &SearchPlan,
        rhythm: &dyn RhythmicContext,
        active: &BTreeMap<ConstraintId, Arc<dyn Propagator>>,
        frozen: &Assignment,
    ) -> SearchStep {
        let Some(mut store) = self.stack.pop() else {
            return SearchStep::Exhausted;
        };
        if !assign_frozen(&mut store, frozen) || propagate_all(csp, active, &mut store).is_err() {
            return SearchStep::Progress;
        }
        let Some(var) = select_variable(csp, plan, rhythm, &store) else {
            if store.domains().iter().any(Dom::is_empty) {
                return SearchStep::Progress;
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
            return SearchStep::Candidate(assignment);
        };

        let mut values = store.domain(var).iter().collect::<Vec<_>>();
        if matches!(plan.val_order, ValOrder::WeightedRandom) {
            for index in (1..values.len()).rev() {
                let swap = (self.rng.next_u64() % (index as u64 + 1)) as usize;
                values.swap(index, swap);
            }
        }
        for value in values.into_iter().rev() {
            let mut child = store.clone();
            if child.assign(var, value) {
                self.stack.push(child);
            }
        }
        SearchStep::Progress
    }
}

fn propagate_all(
    csp: &ScoreCsp,
    active: &BTreeMap<ConstraintId, Arc<dyn Propagator>>,
    store: &mut DomStore,
) -> Result<(), ()> {
    loop {
        let mut changed =
            propagate_fixpoint(csp.propagators(), store).map_err(|_| ())? == PropOutcome::Changed;
        for propagator in active.values() {
            changed |= propagator.prune(store).map_err(|_| ())? == PropOutcome::Changed;
        }
        if !changed {
            return Ok(());
        }
    }
}

fn assign_frozen(store: &mut DomStore, frozen: &Assignment) -> bool {
    frozen.iter().all(|(var, value)| {
        var.0 < store.len() && store.domain(*var).contains(*value) && store.assign(*var, *value)
    })
}

fn select_variable(
    csp: &ScoreCsp,
    plan: &SearchPlan,
    rhythm: &dyn RhythmicContext,
    store: &DomStore,
) -> Option<VarId> {
    let candidates = (0..store.len())
        .map(VarId)
        .filter(|var| store.domain(*var).len() > 1);
    match plan.var_order {
        VarOrder::Lex => candidates.min(),
        VarOrder::MinDomain => candidates.min_by_key(|var| (store.domain(*var).len(), *var)),
        VarOrder::MetricWeightFirst => candidates.max_by(|left, right| {
            metric_weight(csp, rhythm, *left)
                .total_cmp(&metric_weight(csp, rhythm, *right))
                .then_with(|| right.cmp(left))
        }),
        VarOrder::DomWdeg | VarOrder::InterlockPairsFirst => None,
    }
}

fn metric_weight(csp: &ScoreCsp, rhythm: &dyn RhythmicContext, var: VarId) -> f64 {
    csp.variables()
        .get(var.0)
        .and_then(|meta| meta.tick)
        .map_or(0.0, |tick| rhythm.metric_weight(tick))
}

fn compile_constraint(
    csp: &ScoreCsp,
    constraint: ConstraintInstance,
) -> Result<Arc<dyn Propagator>, PostError> {
    let propagator: Arc<dyn Propagator> = match constraint {
        ConstraintInstance::AllDifferent {
            vars,
            pitch_classes_12,
        } => {
            validate_scope(csp, &vars)?;
            if pitch_classes_12 {
                Arc::new(AllDifferent::pitch_classes_12(vars))
            } else {
                Arc::new(AllDifferent::new(vars))
            }
        }
        ConstraintInstance::LinearInterval {
            left,
            right,
            min,
            max,
            absolute,
        } => {
            validate_scope(csp, &[left, right])?;
            if min > max || (absolute && min < 0) {
                return Err(PostError::InvalidInterval { min, max });
            }
            if absolute {
                Arc::new(LinearInterval::absolute(
                    left, right, min as u16, max as u16,
                ))
            } else {
                Arc::new(LinearInterval::signed(left, right, min, max))
            }
        }
        ConstraintInstance::AllowedTable { vars, tuples } => {
            validate_scope(csp, &vars)?;
            if tuples.iter().any(|tuple| tuple.len() != vars.len()) {
                return Err(PostError::DomainTooLarge {
                    what: "allowed tuple arity".into(),
                    size: tuples.iter().map(Vec::len).max().unwrap_or_default(),
                });
            }
            Arc::new(TableWindow::from_allowed(vars, tuples))
        }
        ConstraintInstance::TableWindow { rules, cells } => {
            Arc::new(TableWindow::compile(&rules, &cells, csp.domains())?)
        }
        ConstraintInstance::Element {
            degree,
            pitch,
            table,
        } => {
            validate_scope(csp, &[degree, pitch])?;
            if table.len() > 256 || table.iter().any(|value| *value > 255) {
                return Err(PostError::DomainTooLarge {
                    what: "element table".into(),
                    size: table
                        .iter()
                        .copied()
                        .map(usize::from)
                        .max()
                        .unwrap_or(table.len())
                        .max(table.len()),
                });
            }
            Arc::new(Element::new(degree, pitch, table))
        }
    };
    Ok(propagator)
}

fn validate_scope(csp: &ScoreCsp, scope: &[VarId]) -> Result<(), PostError> {
    if let Some(var) = scope
        .iter()
        .find(|var| var.0 >= csp.variables().len())
        .copied()
    {
        Err(PostError::UnknownVariable(var))
    } else {
        Ok(())
    }
}

fn validate_plan(plan: &SearchPlan) -> Result<(), AnytimeError> {
    if !matches!(plan.explore, Explore::Dfs { .. }) {
        return Err(AnytimeError::UnsupportedPlan(format!(
            "exploration policy {:?}",
            plan.explore
        )));
    }
    if matches!(
        plan.var_order,
        VarOrder::DomWdeg | VarOrder::InterlockPairsFirst
    ) {
        return Err(AnytimeError::UnsupportedPlan(format!(
            "variable ordering {:?}",
            plan.var_order
        )));
    }
    match plan.val_order {
        ValOrder::Lex => Ok(()),
        ValOrder::WeightedRandom if plan.seed.is_some() => Ok(()),
        ValOrder::WeightedRandom => Err(AnytimeError::UnsupportedPlan(
            "weighted_random without a seed".into(),
        )),
        _ => Err(AnytimeError::UnsupportedPlan(format!(
            "value ordering {:?}",
            plan.val_order
        ))),
    }
}

fn variable_ticks(template: &crate::template::PatternTemplate) -> Vec<(VarId, Ticks)> {
    let mut ticks = BTreeSet::new();
    for voice in &template.voices {
        for slot in &voice.slots {
            for value in slot.fields {
                if let crate::template::SlotValue::Var(var) = value {
                    ticks.insert((var, slot.tick));
                }
            }
        }
    }
    ticks.into_iter().collect()
}

fn grid_step(template: &crate::template::PatternTemplate) -> Ticks {
    let duration = template
        .duration_table
        .iter()
        .copied()
        .filter(|duration| *duration > 0)
        .min()
        .unwrap_or(1);
    let onset_step = template
        .voices
        .iter()
        .flat_map(|voice| voice.slots.windows(2))
        .map(|pair| pair[1].tick.saturating_sub(pair[0].tick))
        .filter(|step| *step > 0)
        .min()
        .unwrap_or(duration);
    duration.min(onset_step).max(1)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use neume_core::{HarmonicContext, QUARTER, TickRange};

    use super::*;
    use crate::template::{FieldKind, PatternTemplate, Slot, SlotValue, VarSpec, VoiceTemplate};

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

    fn problem() -> ScoreCsp {
        let vars = (0..3)
            .map(|index| VarSpec::new(VarId(index), FieldKind::Pitch, [60, 62, 64]))
            .collect();
        let slots = (0..3)
            .map(|index| {
                Slot::new(
                    index as Ticks * QUARTER,
                    SlotValue::Var(VarId(index)),
                    SlotValue::Fixed(0),
                    SlotValue::Fixed(100),
                )
            })
            .collect();
        ScoreCsp::from_template(
            &PatternTemplate::new(
                "anytime",
                vec![VoiceTemplate::new("voice", slots)],
                vars,
                vec![QUARTER],
            ),
            &Chromatic,
            &FlatRhythm,
        )
        .unwrap()
    }

    fn handle() -> AnytimeHandle {
        AnytimeSolver::new(problem(), SearchPlan::default(), Arc::new(FlatRhythm))
            .unwrap()
            .spawn()
    }

    fn wait_until(mut predicate: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(2);
        while !predicate() {
            assert!(Instant::now() < deadline, "anytime worker timed out");
            thread::yield_now();
        }
    }

    #[test]
    fn silence_precedes_first_incumbent_and_query_progresses() {
        let csp = problem();
        let state = Arc::new(ArcSwap::from_pointee(PublishedState::default()));
        let frozen = Arc::new(AtomicI64::new(Ticks::MIN));
        let observed = Arc::new(AtomicI64::new(Ticks::MIN));
        let (commands, receiver) = unbounded();
        let ticks = variable_ticks(csp.template());
        let handle = AnytimeHandle {
            state: Arc::clone(&state),
            frozen: Arc::clone(&frozen),
            observed: Arc::clone(&observed),
            commands,
            error: Arc::new(Mutex::new(None)),
            max_event_extent: QUARTER,
            grid_step: QUARTER,
        };
        let query = handle.query(QUARTER).unwrap();
        let before_state = state.load_full();
        let early = query.query(TickRange::new(0, QUARTER));
        assert!(early.is_empty());
        assert!(handle.frozen_up_to() >= QUARTER);
        assert!(
            Arc::ptr_eq(&before_state, &state.load_full()),
            "audio query must not clone or republish solver state"
        );
        assert!(
            matches!(receiver.try_recv(), Err(TryRecvError::Empty)),
            "audio query must not signal through the control channel"
        );

        // Publish the first incumbent after the boundary has already
        // advanced, then observe the same window again. Its values must
        // still be captured into the frozen assignment.
        let assignment = Assignment::from_iter([(VarId(0), 60), (VarId(1), 62), (VarId(2), 64)]);
        state.store(Arc::new(PublishedState {
            incumbent: Some(Arc::new(PublishedIncumbent {
                pattern: Arc::new(csp.realize(&assignment)),
                assignment: Arc::new(assignment),
                score: 0.0,
                revision: 0,
            })),
            frozen_up_to: QUARTER,
            frozen_values: Assignment::new(),
            observed_to: 0,
            muted_from: None,
            revision: 0,
        }));
        assert_eq!(query.query(TickRange::new(0, QUARTER)).len(), 1);
        assert!(
            state.load().frozen_values.is_empty(),
            "audio query leaves frozen-value capture to the worker"
        );
        reconcile_observation(&state, &frozen, &observed, &ticks);
        assert_eq!(state.load().frozen_values.get(&VarId(0)), Some(&60));
    }

    #[test]
    fn every_published_assignment_is_certified() {
        let csp = problem();
        let solver = AnytimeSolver::new(csp, SearchPlan::default(), Arc::new(FlatRhythm)).unwrap();
        let handle = solver.spawn();
        wait_until(|| handle.incumbent().is_some());
        let assignment = handle.incumbent().unwrap().assignment().clone();
        assert!(problem().certify(&assignment).is_empty());
    }

    #[test]
    fn frozen_prefix_survives_post_and_retract() {
        let handle = handle();
        wait_until(|| handle.incumbent().is_some());
        let query = handle.query(QUARTER).unwrap();
        let before = query.query(TickRange::new(0, QUARTER));
        let frozen_pitch = before[0].pitch();

        handle
            .edit(Edit::Post(
                ConstraintId(7),
                ConstraintInstance::AllowedTable {
                    vars: vec![VarId(1)],
                    tuples: vec![vec![64]],
                },
            ))
            .unwrap();
        wait_until(|| {
            handle
                .incumbent()
                .is_some_and(|incumbent| incumbent.revision() >= 1)
        });
        handle.edit(Edit::Retract(ConstraintId(7))).unwrap();
        wait_until(|| {
            handle
                .incumbent()
                .is_some_and(|incumbent| incumbent.revision() >= 2)
        });
        let mut after = Vec::new();
        wait_until(|| {
            after = query.query(TickRange::new(0, QUARTER));
            !after.is_empty()
        });
        assert_eq!(after[0].pitch(), frozen_pitch);
    }

    #[test]
    fn objective_publications_are_monotone_within_a_revision() {
        let objective = AnytimeObjective::new("high", |_csp, assignment| {
            -f64::from(assignment.values().copied().sum::<u16>())
        });
        let solver = AnytimeSolver::new(problem(), SearchPlan::default(), Arc::new(FlatRhythm))
            .unwrap()
            .with_objective(objective);
        let handle = solver.spawn();
        let mut observed = Vec::new();
        wait_until(|| {
            if let Some(incumbent) = handle.incumbent() {
                observed.push(incumbent.score());
            }
            observed.last().is_some_and(|score| *score <= -192.0)
        });
        assert!(observed.windows(2).all(|pair| pair[1] <= pair[0]));
    }

    #[test]
    fn scheduled_edit_never_leaks_before_its_boundary() {
        let handle = handle();
        wait_until(|| handle.incumbent().is_some());
        let query = handle.query(QUARTER).unwrap();
        handle
            .edit_at(
                2 * QUARTER,
                Edit::Post(
                    ConstraintId(9),
                    ConstraintInstance::AllowedTable {
                        vars: vec![VarId(2)],
                        tuples: vec![vec![64]],
                    },
                ),
            )
            .unwrap();
        assert!(!query.query(TickRange::new(QUARTER, 2 * QUARTER)).is_empty());
        let at_boundary = query.query(TickRange::new(2 * QUARTER, 3 * QUARTER));
        assert!(
            at_boundary.is_empty() || at_boundary.iter().all(|event| event.pitch() == 64),
            "boundary emitted a stale incumbent"
        );
    }

    #[test]
    fn unsafe_note_off_horizon_is_rejected() {
        let handle = handle();
        assert_eq!(
            handle.query(QUARTER - 1).unwrap_err(),
            AnytimeError::UnsafeCommitHorizon {
                commit_horizon: QUARTER - 1,
                max_event_extent: QUARTER,
            }
        );
    }
}
