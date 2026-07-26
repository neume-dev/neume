//! Bounded background realization with immutable snapshots and monotone freeze.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use arc_swap::ArcSwap;
use crossbeam_channel::{Receiver, RecvTimeoutError, Sender, unbounded};
use neume_structure::{DiagramId, EntityId, RealizationId};

use crate::{RealizationEngine, RealizationRequest, RealizationSearchResult};

const WORKER_IDLE_WAIT: Duration = Duration::from_millis(2);

/// One identity-stable selection inside the immutable committed prefix.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommittedSelection {
    /// Stable selected-result identity.
    pub result_id: RealizationId,
    /// Stable concrete diagram identity.
    pub diagram_id: DiagramId,
    /// Complete concrete entity identities in canonical order.
    pub entity_ids: Vec<EntityId>,
}

/// Immutable state published only by the non-real-time worker.
#[derive(Clone, Debug, Default)]
pub struct LiveRealizationSnapshot {
    revision: u64,
    frozen_prefix: usize,
    committed: Vec<CommittedSelection>,
    incumbent: Option<Arc<RealizationSearchResult>>,
    last_error: Option<LiveRealizationError>,
    worker_searches: u64,
}

impl LiveRealizationSnapshot {
    /// Return the edit revision represented by this snapshot.
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    /// Return the worker-published monotone prefix length.
    #[must_use]
    pub const fn frozen_prefix(&self) -> usize {
        self.frozen_prefix
    }

    /// Return stable identities committed behind the freeze boundary.
    #[must_use]
    pub fn committed(&self) -> &[CommittedSelection] {
        &self.committed
    }

    /// Return the complete best result for the current bounded horizon.
    #[must_use]
    pub const fn incumbent(&self) -> Option<&Arc<RealizationSearchResult>> {
        self.incumbent.as_ref()
    }

    /// Return the most recent asynchronous worker diagnostic.
    #[must_use]
    pub const fn last_error(&self) -> Option<&LiveRealizationError> {
        self.last_error.as_ref()
    }

    /// Return the number of searches performed exclusively by the worker.
    #[must_use]
    pub const fn worker_searches(&self) -> u64 {
        self.worker_searches
    }
}

/// Live realization construction, edit, or publication failure.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LiveRealizationError {
    /// A live worker must have a finite positive horizon.
    #[error("live realization horizon must be positive")]
    ZeroHorizon,
    /// No realization positions were supplied.
    #[error("live realization requires at least one request")]
    EmptyRequests,
    /// A control edit attempted to alter committed material.
    #[error("cannot edit from position {requested}; committed prefix ends at {frozen_prefix}")]
    EditBehindFreeze {
        /// Requested first replacement position.
        requested: usize,
        /// Current monotone prefix length.
        frozen_prefix: usize,
    },
    /// A seek attempted to rewind committed material.
    #[error("cannot rewind to position {requested}; committed prefix ends at {frozen_prefix}")]
    RewindBehindFreeze {
        /// Requested cursor position.
        requested: usize,
        /// Current monotone prefix length.
        frozen_prefix: usize,
    },
    /// A new incumbent changed identity behind the freeze boundary.
    #[error("worker result changed committed identity at position {position}")]
    CommittedIdentityChanged {
        /// First unstable committed position.
        position: usize,
    },
    /// The underlying exact realization failed.
    #[error("bounded realization failed: {0}")]
    Search(String),
    /// Worker command channel closed.
    #[error("live realization worker is no longer running")]
    WorkerStopped,
}

enum WorkerCommand {
    ReplaceFuture {
        from_position: usize,
        replacement: Vec<RealizationRequest>,
    },
}

/// Owned live problem that starts the generalized realization worker.
pub struct LiveRealizer {
    engine: RealizationEngine,
    requests: Vec<RealizationRequest>,
    maximum_horizon: usize,
}

impl LiveRealizer {
    /// Construct a bounded worker problem.
    ///
    /// # Errors
    ///
    /// Returns [`LiveRealizationError::ZeroHorizon`] for a zero bound or
    /// [`LiveRealizationError::EmptyRequests`] for an empty progression.
    pub fn new(
        engine: RealizationEngine,
        requests: Vec<RealizationRequest>,
        maximum_horizon: usize,
    ) -> Result<Self, LiveRealizationError> {
        if maximum_horizon == 0 {
            return Err(LiveRealizationError::ZeroHorizon);
        }
        if requests.is_empty() {
            return Err(LiveRealizationError::EmptyRequests);
        }
        Ok(Self {
            engine,
            requests,
            maximum_horizon,
        })
    }

    /// Spawn the only thread permitted to run realization search.
    ///
    /// # Panics
    ///
    /// Panics only if the operating system cannot create the worker thread.
    #[must_use]
    pub fn spawn(self) -> LiveRealizationHandle {
        let state = Arc::new(ArcSwap::from_pointee(LiveRealizationSnapshot::default()));
        let frozen_prefix = Arc::new(AtomicUsize::new(0));
        let observed_position = Arc::new(AtomicUsize::new(0));
        let (commands, receiver) = unbounded();
        let worker_state = Arc::clone(&state);
        let worker_frozen = Arc::clone(&frozen_prefix);
        thread::Builder::new()
            .name("neume-realization-worker".to_owned())
            .spawn(move || run_worker(self, &receiver, &worker_state, &worker_frozen))
            .expect("operating system rejected realization worker thread");
        LiveRealizationHandle {
            state,
            frozen_prefix,
            observed_position,
            commands,
        }
    }
}

/// Cloneable non-blocking observation and control handle.
#[derive(Clone)]
pub struct LiveRealizationHandle {
    state: Arc<ArcSwap<LiveRealizationSnapshot>>,
    frozen_prefix: Arc<AtomicUsize>,
    observed_position: Arc<AtomicUsize>,
    commands: Sender<WorkerCommand>,
}

impl LiveRealizationHandle {
    /// Atomically load one immutable worker snapshot.
    ///
    /// This observation performs no search, schema interpretation, channel
    /// receive, mutex acquisition, or user callback.
    #[must_use]
    pub fn snapshot(&self) -> Arc<LiveRealizationSnapshot> {
        self.state.load_full()
    }

    /// Audio-side observation that monotonically commits `commit_through`.
    ///
    /// The method is bounded to two atomics and one immutable `Arc` load.
    #[must_use]
    pub fn observe_audio(&self, commit_through: usize) -> Arc<LiveRealizationSnapshot> {
        self.frozen_prefix
            .fetch_max(commit_through, Ordering::AcqRel);
        self.observed_position
            .fetch_max(commit_through, Ordering::Release);
        self.state.load_full()
    }

    /// Return the immediate monotone freeze boundary.
    #[must_use]
    pub fn frozen_prefix(&self) -> usize {
        self.frozen_prefix.load(Ordering::Acquire)
    }

    /// Replace only an unfrozen future suffix.
    ///
    /// # Errors
    ///
    /// Returns [`LiveRealizationError::EditBehindFreeze`] when the edit
    /// overlaps committed material, or [`LiveRealizationError::WorkerStopped`]
    /// after worker shutdown.
    pub fn replace_future(
        &self,
        from_position: usize,
        replacement: Vec<RealizationRequest>,
    ) -> Result<(), LiveRealizationError> {
        let frozen_prefix = self.frozen_prefix();
        if from_position < frozen_prefix {
            return Err(LiveRealizationError::EditBehindFreeze {
                requested: from_position,
                frozen_prefix,
            });
        }
        self.commands
            .send(WorkerCommand::ReplaceFuture {
                from_position,
                replacement,
            })
            .map_err(|_| LiveRealizationError::WorkerStopped)
    }

    /// Validate a live cursor move without permitting a rewind behind freeze.
    ///
    /// # Errors
    ///
    /// Returns [`LiveRealizationError::RewindBehindFreeze`] when `requested`
    /// precedes committed material.
    pub fn seek(&self, requested: usize) -> Result<(), LiveRealizationError> {
        let frozen_prefix = self.frozen_prefix();
        if requested < frozen_prefix {
            return Err(LiveRealizationError::RewindBehindFreeze {
                requested,
                frozen_prefix,
            });
        }
        self.observed_position
            .fetch_max(requested, Ordering::Release);
        Ok(())
    }
}

fn run_worker(
    problem: LiveRealizer,
    commands: &Receiver<WorkerCommand>,
    state: &Arc<ArcSwap<LiveRealizationSnapshot>>,
    frozen_prefix: &Arc<AtomicUsize>,
) {
    let LiveRealizer {
        engine,
        mut requests,
        maximum_horizon,
    } = problem;
    let mut revision = 0_u64;
    let mut worker_searches = 0_u64;
    publish_search(
        &engine,
        &requests,
        maximum_horizon,
        revision,
        &mut worker_searches,
        state,
        frozen_prefix,
    );

    loop {
        match commands.recv_timeout(WORKER_IDLE_WAIT) {
            Ok(WorkerCommand::ReplaceFuture {
                from_position,
                replacement,
            }) => {
                let frozen = frozen_prefix.load(Ordering::Acquire);
                if from_position < frozen {
                    publish_error(
                        state,
                        &LiveRealizationError::EditBehindFreeze {
                            requested: from_position,
                            frozen_prefix: frozen,
                        },
                    );
                    continue;
                }
                requests.truncate(from_position);
                requests.extend(replacement);
                if requests.is_empty() {
                    publish_error(state, &LiveRealizationError::EmptyRequests);
                    continue;
                }
                revision = revision.saturating_add(1);
                publish_search(
                    &engine,
                    &requests,
                    maximum_horizon,
                    revision,
                    &mut worker_searches,
                    state,
                    frozen_prefix,
                );
            }
            Err(RecvTimeoutError::Timeout) => refresh_freeze(state, frozen_prefix),
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn publish_search(
    engine: &RealizationEngine,
    requests: &[RealizationRequest],
    maximum_horizon: usize,
    revision: u64,
    worker_searches: &mut u64,
    state: &Arc<ArcSwap<LiveRealizationSnapshot>>,
    frozen_prefix: &Arc<AtomicUsize>,
) {
    *worker_searches = worker_searches.saturating_add(1);
    let horizon = requests.len().min(maximum_horizon);
    match engine.realize(&requests[..horizon]) {
        Ok(result) => {
            let result = Arc::new(result);
            let frozen = frozen_prefix
                .load(Ordering::Acquire)
                .min(result.selected().len());
            let current = state.load();
            if let Some(position) = unstable_prefix(current.incumbent(), &result, frozen) {
                publish_error(
                    state,
                    &LiveRealizationError::CommittedIdentityChanged { position },
                );
                return;
            }
            let committed = committed_prefix(&result, frozen);
            state.store(Arc::new(LiveRealizationSnapshot {
                revision,
                frozen_prefix: frozen,
                committed,
                incumbent: Some(result),
                last_error: None,
                worker_searches: *worker_searches,
            }));
        }
        Err(error) => publish_error(state, &LiveRealizationError::Search(error.to_string())),
    }
}

fn unstable_prefix(
    current: Option<&Arc<RealizationSearchResult>>,
    next: &RealizationSearchResult,
    frozen: usize,
) -> Option<usize> {
    let current = current?;
    (0..frozen).find(|position| {
        let left = current.selected().get(*position);
        let right = next.selected().get(*position);
        left.zip(right).is_none_or(|(left, right)| {
            left.id() != right.id()
                || left
                    .candidate()
                    .concrete()
                    .entities()
                    .map(neume_structure::Entity::id)
                    .ne(right
                        .candidate()
                        .concrete()
                        .entities()
                        .map(neume_structure::Entity::id))
        })
    })
}

fn committed_prefix(result: &RealizationSearchResult, frozen: usize) -> Vec<CommittedSelection> {
    result
        .selected()
        .iter()
        .take(frozen)
        .map(|selected| CommittedSelection {
            result_id: selected.id(),
            diagram_id: selected.candidate().concrete().id(),
            entity_ids: selected
                .candidate()
                .concrete()
                .entities()
                .map(neume_structure::Entity::id)
                .collect(),
        })
        .collect()
}

fn refresh_freeze(state: &Arc<ArcSwap<LiveRealizationSnapshot>>, frozen_prefix: &Arc<AtomicUsize>) {
    let current = state.load();
    let Some(incumbent) = current.incumbent.clone() else {
        return;
    };
    let frozen = frozen_prefix
        .load(Ordering::Acquire)
        .min(incumbent.selected().len());
    if frozen == current.frozen_prefix {
        return;
    }
    state.store(Arc::new(LiveRealizationSnapshot {
        revision: current.revision,
        frozen_prefix: frozen,
        committed: committed_prefix(&incumbent, frozen),
        incumbent: Some(incumbent),
        last_error: current.last_error.clone(),
        worker_searches: current.worker_searches,
    }));
}

fn publish_error(state: &Arc<ArcSwap<LiveRealizationSnapshot>>, error: &LiveRealizationError) {
    state.rcu(|current| {
        let mut next = (**current).clone();
        next.last_error = Some(error.clone());
        Arc::new(next)
    });
}
