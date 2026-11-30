//! Bounded background realization with immutable snapshots and monotone freeze.

use std::sync::Arc;
use std::thread;
use std::time::Duration;

use neume_solve::{AnytimeControl, AnytimeWorker, anytime_control};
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
    window_start: usize,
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

    /// Return the absolute request position represented by selection zero.
    #[must_use]
    pub const fn window_start(&self) -> usize {
        self.window_start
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
        let (control, worker) = anytime_control(LiveRealizationSnapshot::default(), 0);
        thread::Builder::new()
            .name("neume-realization-worker".to_owned())
            .spawn(move || run_worker(self, &worker))
            .expect("operating system rejected realization worker thread");
        LiveRealizationHandle { control }
    }
}

/// Cloneable non-blocking observation and control handle.
#[derive(Clone)]
pub struct LiveRealizationHandle {
    control: AnytimeControl<LiveRealizationSnapshot, WorkerCommand>,
}

impl LiveRealizationHandle {
    /// Atomically load one immutable worker snapshot.
    ///
    /// This observation performs no search, schema interpretation, channel
    /// receive, mutex acquisition, or user callback.
    #[must_use]
    pub fn snapshot(&self) -> Arc<LiveRealizationSnapshot> {
        self.control.snapshot()
    }

    /// Audio-side observation that monotonically commits `commit_through`.
    ///
    /// The method is bounded to two atomics and one immutable `Arc` load.
    #[must_use]
    pub fn observe_audio(&self, commit_through: usize) -> Arc<LiveRealizationSnapshot> {
        let snapshot = self.control.snapshot();
        let safely_published_end = snapshot
            .incumbent()
            .map_or(snapshot.frozen_prefix, |result| {
                snapshot
                    .window_start
                    .saturating_add(result.selected().len())
            });
        let position = position_to_i64(commit_through.min(safely_published_end));
        self.control.advance(position, position);
        snapshot
    }

    /// Return the immediate monotone freeze boundary.
    #[must_use]
    pub fn frozen_prefix(&self) -> usize {
        position_from_i64(self.control.frozen())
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
        self.control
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
        let position = position_to_i64(requested);
        let _ = self.control.observe(self.control.frozen(), position);
        Ok(())
    }
}

fn run_worker(
    problem: LiveRealizer,
    worker: &AnytimeWorker<LiveRealizationSnapshot, WorkerCommand>,
) {
    let LiveRealizer {
        engine,
        mut requests,
        maximum_horizon,
    } = problem;
    let mut revision = 0_u64;
    let mut worker_searches = 0_u64;
    let mut window_start = 0_usize;
    publish_search(
        &engine,
        &requests,
        maximum_horizon,
        revision,
        &mut worker_searches,
        window_start,
        worker,
    );

    loop {
        match worker.recv_timeout(WORKER_IDLE_WAIT) {
            Ok(WorkerCommand::ReplaceFuture {
                from_position,
                replacement,
            }) => {
                let frozen = position_from_i64(worker.frozen());
                if from_position < frozen {
                    publish_error(
                        worker,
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
                    publish_error(worker, &LiveRealizationError::EmptyRequests);
                    continue;
                }
                revision = revision.saturating_add(1);
                publish_search(
                    &engine,
                    &requests,
                    maximum_horizon,
                    revision,
                    &mut worker_searches,
                    window_start,
                    worker,
                );
            }
            Err(error) if error.is_timeout() => {
                let available_end = worker
                    .snapshot()
                    .incumbent()
                    .map_or(window_start, |result| {
                        window_start.saturating_add(result.selected().len())
                    });
                let frozen = position_from_i64(worker.frozen())
                    .min(requests.len())
                    .min(available_end);
                if frozen > window_start {
                    commit_and_slide(worker, frozen);
                    window_start = frozen;
                    if window_start < requests.len() {
                        publish_search(
                            &engine,
                            &requests,
                            maximum_horizon,
                            revision,
                            &mut worker_searches,
                            window_start,
                            worker,
                        );
                    }
                }
            }
            Err(_) => break,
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
    window_start: usize,
    worker: &AnytimeWorker<LiveRealizationSnapshot, WorkerCommand>,
) {
    *worker_searches = worker_searches.saturating_add(1);
    let window_end = window_start
        .saturating_add(maximum_horizon)
        .min(requests.len());
    match engine.realize(&requests[window_start..window_end]) {
        Ok(result) => {
            let result = Arc::new(result);
            let frozen = position_from_i64(worker.frozen()).min(window_end);
            let current = worker.snapshot();
            let stable_in_window = frozen.saturating_sub(window_start);
            if current.window_start == window_start
                && let Some(position) =
                    unstable_prefix(current.incumbent(), &result, stable_in_window)
            {
                publish_error(
                    worker,
                    &LiveRealizationError::CommittedIdentityChanged {
                        position: window_start + position,
                    },
                );
                return;
            }
            worker.publish(Arc::new(LiveRealizationSnapshot {
                revision,
                window_start,
                frozen_prefix: frozen,
                committed: current.committed.clone(),
                incumbent: Some(result),
                last_error: None,
                worker_searches: *worker_searches,
            }));
        }
        Err(error) => publish_error(worker, &LiveRealizationError::Search(error.to_string())),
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

fn committed_prefix(result: &RealizationSearchResult, count: usize) -> Vec<CommittedSelection> {
    result
        .selected()
        .iter()
        .take(count)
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

fn commit_and_slide(worker: &AnytimeWorker<LiveRealizationSnapshot, WorkerCommand>, frozen: usize) {
    worker.update(|current| {
        let Some(incumbent) = current.incumbent.clone() else {
            return Arc::clone(current);
        };
        let count = frozen
            .saturating_sub(current.window_start)
            .min(incumbent.selected().len());
        let mut next = (**current).clone();
        next.frozen_prefix = frozen;
        next.committed.extend(committed_prefix(&incumbent, count));
        Arc::new(next)
    });
}

fn publish_error(
    worker: &AnytimeWorker<LiveRealizationSnapshot, WorkerCommand>,
    error: &LiveRealizationError,
) {
    worker.update(|current| {
        let mut next = (**current).clone();
        next.last_error = Some(error.clone());
        Arc::new(next)
    });
}

fn position_to_i64(position: usize) -> i64 {
    i64::try_from(position).unwrap_or(i64::MAX)
}

fn position_from_i64(position: i64) -> usize {
    usize::try_from(position.max(0)).unwrap_or(usize::MAX)
}
