//! Generic lock-free publication and monotone-control substrate for workers.

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

use arc_swap::ArcSwap;
use crossbeam_channel::{Receiver, RecvTimeoutError, SendError, Sender, TryRecvError, unbounded};

/// Reader/control half shared by any bounded background search.
pub struct AnytimeControl<S, C> {
    state: Arc<ArcSwap<S>>,
    frozen: Arc<AtomicI64>,
    observed: Arc<AtomicI64>,
    commands: Sender<C>,
}

impl<S, C> Clone for AnytimeControl<S, C> {
    fn clone(&self) -> Self {
        Self {
            state: Arc::clone(&self.state),
            frozen: Arc::clone(&self.frozen),
            observed: Arc::clone(&self.observed),
            commands: self.commands.clone(),
        }
    }
}

impl<S, C> AnytimeControl<S, C> {
    /// Borrow immutable-state storage for specialized lock-free query adapters.
    #[doc(hidden)]
    #[must_use]
    pub const fn state_storage(&self) -> &Arc<ArcSwap<S>> {
        &self.state
    }

    /// Load one immutable state without locking or invoking user code.
    #[must_use]
    pub fn snapshot(&self) -> Arc<S> {
        self.state.load_full()
    }

    /// Monotonically advance observation and freeze, then load state.
    #[must_use]
    pub fn observe(&self, freeze_to: i64, observed_to: i64) -> Arc<S> {
        self.advance(freeze_to, observed_to);
        self.state.load_full()
    }

    /// Monotonically advance observation and freeze without loading state.
    ///
    /// This is useful when a caller must first inspect one immutable snapshot
    /// to clamp the requested boundary and then return that same snapshot.
    pub fn advance(&self, freeze_to: i64, observed_to: i64) {
        self.frozen.fetch_max(freeze_to, Ordering::AcqRel);
        self.observed.fetch_max(observed_to, Ordering::Release);
    }

    /// Return the immediate monotone freeze boundary.
    #[must_use]
    pub fn frozen(&self) -> i64 {
        self.frozen.load(Ordering::Acquire)
    }

    /// Return the immediate monotone observation boundary.
    #[must_use]
    pub fn observed(&self) -> i64 {
        self.observed.load(Ordering::Acquire)
    }

    /// Send one non-real-time control command.
    ///
    /// # Errors
    ///
    /// Returns the command when the worker has stopped.
    pub fn send(&self, command: C) -> Result<(), SendError<C>> {
        self.commands.send(command)
    }

    /// Atomically replace state derived from the current immutable value.
    pub fn update(&self, mut update: impl FnMut(&Arc<S>) -> Arc<S>) {
        self.state.rcu(|current| update(current));
    }
}

/// Worker-only half of [`AnytimeControl`].
pub struct AnytimeWorker<S, C> {
    state: Arc<ArcSwap<S>>,
    frozen: Arc<AtomicI64>,
    observed: Arc<AtomicI64>,
    commands: Receiver<C>,
}

impl<S, C> AnytimeWorker<S, C> {
    /// Borrow immutable-state storage for specialized worker algorithms.
    #[doc(hidden)]
    #[must_use]
    pub const fn state_storage(&self) -> &Arc<ArcSwap<S>> {
        &self.state
    }

    /// Borrow the freeze atomic for specialized worker algorithms.
    #[doc(hidden)]
    #[must_use]
    pub fn frozen_storage(&self) -> &AtomicI64 {
        &self.frozen
    }

    /// Borrow the observation atomic for specialized worker algorithms.
    #[doc(hidden)]
    #[must_use]
    pub fn observed_storage(&self) -> &AtomicI64 {
        &self.observed
    }

    /// Borrow the command receiver for specialized worker algorithms.
    #[doc(hidden)]
    #[must_use]
    pub const fn receiver(&self) -> &Receiver<C> {
        &self.commands
    }

    /// Load the current immutable state.
    #[must_use]
    pub fn snapshot(&self) -> Arc<S> {
        self.state.load_full()
    }

    /// Publish a complete immutable state.
    pub fn publish(&self, state: Arc<S>) {
        self.state.store(state);
    }

    /// Update state atomically.
    pub fn update(&self, mut update: impl FnMut(&Arc<S>) -> Arc<S>) {
        self.state.rcu(|current| update(current));
    }

    /// Read the requested monotone freeze boundary.
    #[must_use]
    pub fn frozen(&self) -> i64 {
        self.frozen.load(Ordering::Acquire)
    }

    /// Read the requested monotone observation boundary.
    #[must_use]
    pub fn observed(&self) -> i64 {
        self.observed.load(Ordering::Acquire)
    }

    /// Poll for a command.
    ///
    /// # Errors
    ///
    /// Distinguishes an empty queue from a disconnected controller.
    pub fn try_recv(&self) -> Result<C, TryRecvError> {
        self.commands.try_recv()
    }

    /// Wait for a command for at most `timeout`.
    ///
    /// # Errors
    ///
    /// Distinguishes timeout from controller disconnection.
    pub fn recv_timeout(&self, timeout: Duration) -> Result<C, RecvTimeoutError> {
        self.commands.recv_timeout(timeout)
    }
}

/// Construct paired control and worker endpoints.
#[must_use]
pub fn anytime_control<S, C>(
    initial: S,
    initial_position: i64,
) -> (AnytimeControl<S, C>, AnytimeWorker<S, C>) {
    let state = Arc::new(ArcSwap::from_pointee(initial));
    let frozen = Arc::new(AtomicI64::new(initial_position));
    let observed = Arc::new(AtomicI64::new(initial_position));
    let (commands, receiver) = unbounded();
    (
        AnytimeControl {
            state: Arc::clone(&state),
            frozen: Arc::clone(&frozen),
            observed: Arc::clone(&observed),
            commands,
        },
        AnytimeWorker {
            state,
            frozen,
            observed,
            commands: receiver,
        },
    )
}
