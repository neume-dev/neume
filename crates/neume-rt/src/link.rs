//! Provider-neutral network beat synchronization.
//!
//! [`LinkSync`] is the runtime boundary for an optional Ableton Link
//! implementation. The MIT workspace does not bundle a Link provider because
//! the available Rust binding includes GPLv2+ code. Applications with a
//! separately licensed provider can install it through [`LinkProvider`].
//!
//! The provider owns its threads and network state. Runtime and audio code only
//! issue bounded control calls and read a lock-free [`LinkSnapshot`].

use std::sync::Arc;

/// Default quantum in beats per bar.
pub const DEFAULT_QUANTUM: f64 = 4.0;

/// Snapshot of a provider's shared session timeline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinkSnapshot {
    /// `true` when synchronization is enabled.
    pub enabled: bool,
    /// Remote peers on the network, excluding this process.
    pub num_peers: usize,
    /// Current session tempo in BPM.
    pub bpm: f64,
    /// Current beat position on the shared timeline.
    pub beat: f64,
    /// Current phase inside the quantum.
    pub phase: f64,
    /// Quantum used to compute beat and phase.
    pub quantum: f64,
    /// `true` when the shared timeline is rolling.
    pub is_playing: bool,
}

impl Default for LinkSnapshot {
    fn default() -> Self {
        Self {
            enabled: false,
            num_peers: 0,
            bpm: neume_engine::transport::DEFAULT_BPM,
            beat: 0.0,
            phase: 0.0,
            quantum: DEFAULT_QUANTUM,
            is_playing: false,
        }
    }
}

/// Failure reported by an optional synchronization provider.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LinkProviderError {
    /// No provider was installed in this MIT build.
    #[error("Ableton Link is unavailable: {reason}")]
    Unavailable {
        /// Actionable reason suitable for CLI and TUI diagnostics.
        reason: &'static str,
    },
    /// An installed provider rejected a control operation.
    #[error("Ableton Link provider failed: {message}")]
    Provider {
        /// Provider-owned diagnostic.
        message: String,
    },
}

/// Application-supplied network beat provider.
///
/// Implementations must keep [`snapshot`](Self::snapshot) lock-free and make
/// each control method bounded. Slow network discovery and teardown belong on
/// provider-owned worker threads.
pub trait LinkProvider: Send + Sync {
    /// Whether this provider can join a Link session.
    fn is_available(&self) -> bool;

    /// Explain why this provider is unavailable, when applicable.
    fn unavailable_reason(&self) -> Option<&'static str>;

    /// Enable network synchronization.
    fn enable(&self) -> Result<(), LinkProviderError>;

    /// Disable network synchronization.
    fn disable(&self) -> Result<(), LinkProviderError>;

    /// Publish a tempo change.
    fn set_bpm(&self, bpm: f64) -> Result<(), LinkProviderError>;

    /// Publish a transport start.
    fn start(&self) -> Result<(), LinkProviderError>;

    /// Publish a transport stop.
    fn stop(&self) -> Result<(), LinkProviderError>;

    /// Set the beat quantum.
    fn set_quantum(&self, quantum: f64) -> Result<(), LinkProviderError>;

    /// Read the latest provider state without locking.
    fn snapshot(&self) -> LinkSnapshot;
}

const UNAVAILABLE_REASON: &str =
    "this MIT build has no separately licensed Link provider installed";

struct UnavailableProvider {
    snapshot: LinkSnapshot,
}

impl UnavailableProvider {
    fn error() -> LinkProviderError {
        LinkProviderError::Unavailable {
            reason: UNAVAILABLE_REASON,
        }
    }
}

impl LinkProvider for UnavailableProvider {
    fn is_available(&self) -> bool {
        false
    }

    fn unavailable_reason(&self) -> Option<&'static str> {
        Some(UNAVAILABLE_REASON)
    }

    fn enable(&self) -> Result<(), LinkProviderError> {
        Err(Self::error())
    }

    fn disable(&self) -> Result<(), LinkProviderError> {
        Ok(())
    }

    fn set_bpm(&self, _bpm: f64) -> Result<(), LinkProviderError> {
        Err(Self::error())
    }

    fn start(&self) -> Result<(), LinkProviderError> {
        Err(Self::error())
    }

    fn stop(&self) -> Result<(), LinkProviderError> {
        Err(Self::error())
    }

    fn set_quantum(&self, _quantum: f64) -> Result<(), LinkProviderError> {
        Err(Self::error())
    }

    fn snapshot(&self) -> LinkSnapshot {
        self.snapshot
    }
}

/// Provider-neutral synchronization handle used by [`crate::PulseClock`].
pub struct LinkSync {
    provider: Arc<dyn LinkProvider>,
}

impl LinkSync {
    /// Construct the default MIT boundary with no provider installed.
    #[must_use]
    pub fn unavailable(initial_bpm: f64) -> Self {
        Self {
            provider: Arc::new(UnavailableProvider {
                snapshot: LinkSnapshot {
                    bpm: initial_bpm.max(1.0),
                    ..LinkSnapshot::default()
                },
            }),
        }
    }

    /// Install an application-owned, separately licensed provider.
    #[must_use]
    pub fn with_provider(provider: Arc<dyn LinkProvider>) -> Self {
        Self { provider }
    }

    /// Whether a usable provider is installed.
    #[must_use]
    pub fn is_available(&self) -> bool {
        self.provider.is_available()
    }

    /// Provider availability diagnostic.
    #[must_use]
    pub fn unavailable_reason(&self) -> Option<&'static str> {
        self.provider.unavailable_reason()
    }

    /// Enable synchronization.
    pub fn enable(&self) -> Result<(), LinkProviderError> {
        self.provider.enable()
    }

    /// Disable synchronization.
    pub fn disable(&self) -> Result<(), LinkProviderError> {
        self.provider.disable()
    }

    /// Publish a tempo change.
    pub fn set_bpm(&self, bpm: f64) -> Result<(), LinkProviderError> {
        self.provider.set_bpm(bpm.max(1.0))
    }

    /// Publish a transport start.
    pub fn start(&self) -> Result<(), LinkProviderError> {
        self.provider.start()
    }

    /// Publish a transport stop.
    pub fn stop(&self) -> Result<(), LinkProviderError> {
        self.provider.stop()
    }

    /// Set the beat quantum.
    pub fn set_quantum(&self, quantum: f64) -> Result<(), LinkProviderError> {
        self.provider.set_quantum(quantum.max(0.0625))
    }

    /// Read the latest provider state without locking.
    #[must_use]
    pub fn snapshot(&self) -> LinkSnapshot {
        self.provider.snapshot()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

    use super::*;

    struct TestProvider {
        enabled: AtomicBool,
        bpm_bits: AtomicU64,
    }

    impl TestProvider {
        fn new() -> Self {
            Self {
                enabled: AtomicBool::new(false),
                bpm_bits: AtomicU64::new(120.0_f64.to_bits()),
            }
        }
    }

    impl LinkProvider for TestProvider {
        fn is_available(&self) -> bool {
            true
        }

        fn unavailable_reason(&self) -> Option<&'static str> {
            None
        }

        fn enable(&self) -> Result<(), LinkProviderError> {
            self.enabled.store(true, Ordering::Release);
            Ok(())
        }

        fn disable(&self) -> Result<(), LinkProviderError> {
            self.enabled.store(false, Ordering::Release);
            Ok(())
        }

        fn set_bpm(&self, bpm: f64) -> Result<(), LinkProviderError> {
            self.bpm_bits.store(bpm.to_bits(), Ordering::Release);
            Ok(())
        }

        fn start(&self) -> Result<(), LinkProviderError> {
            Ok(())
        }

        fn stop(&self) -> Result<(), LinkProviderError> {
            Ok(())
        }

        fn set_quantum(&self, _quantum: f64) -> Result<(), LinkProviderError> {
            Ok(())
        }

        fn snapshot(&self) -> LinkSnapshot {
            LinkSnapshot {
                enabled: self.enabled.load(Ordering::Acquire),
                bpm: f64::from_bits(self.bpm_bits.load(Ordering::Acquire)),
                ..LinkSnapshot::default()
            }
        }
    }

    #[test]
    fn default_boundary_reports_unavailable_truthfully() {
        let sync = LinkSync::unavailable(96.0);
        assert!(!sync.is_available());
        let error = sync.enable().unwrap_err();
        assert!(error.to_string().contains("separately licensed"));
        assert!((sync.snapshot().bpm - 96.0).abs() < f64::EPSILON);
        assert!(!sync.snapshot().enabled);
    }

    #[test]
    fn installed_provider_drives_the_snapshot() {
        let provider = Arc::new(TestProvider::new());
        let sync = LinkSync::with_provider(provider);
        assert!(sync.is_available());
        sync.enable().unwrap();
        sync.set_bpm(140.0).unwrap();
        let snapshot = sync.snapshot();
        assert!(snapshot.enabled);
        assert!((snapshot.bpm - 140.0).abs() < f64::EPSILON);
        sync.disable().unwrap();
        assert!(!sync.snapshot().enabled);
    }
}
