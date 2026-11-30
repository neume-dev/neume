//! Atomic publication of the immutable endpoint namespace.
//!
//! This application-edge value is the single revision authority consumed by
//! OSC admission and protocol discovery. It owns no current control values,
//! protocol document, runtime handle, or transport identity.

use std::sync::{Arc, Mutex};

use arc_swap::ArcSwap;
use neume_bus::EndpointNamespace;
use thiserror::Error;

/// One immutable endpoint namespace and its monotonic discovery revision.
pub struct EndpointRevision {
    revision: u64,
    namespace: Arc<EndpointNamespace>,
}

impl EndpointRevision {
    /// Monotonic discovery revision. This is distinct from owner control state.
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    /// Exact immutable owner-backed namespace at this revision.
    #[must_use]
    pub fn namespace(&self) -> &Arc<EndpointNamespace> {
        &self.namespace
    }
}

/// Single atomic endpoint-revision publication shared by protocol consumers.
pub struct EndpointPublication {
    current: ArcSwap<EndpointRevision>,
    publish_guard: Mutex<()>,
}

impl EndpointPublication {
    /// Construct revision zero from an owner-backed namespace.
    #[must_use]
    pub fn new(namespace: EndpointNamespace) -> Self {
        Self {
            current: ArcSwap::from_pointee(EndpointRevision {
                revision: 0,
                namespace: Arc::new(namespace),
            }),
            publish_guard: Mutex::new(()),
        }
    }

    /// Load one internally consistent immutable revision.
    #[must_use]
    pub fn snapshot(&self) -> Arc<EndpointRevision> {
        self.current.load_full()
    }

    /// Publish a strictly newer namespace revision atomically.
    ///
    /// # Errors
    ///
    /// Returns [`EndpointPublicationError::StaleRevision`] if `revision` is
    /// not newer than the current revision, or
    /// [`EndpointPublicationError::Poisoned`] after mutex poisoning.
    pub fn publish(
        &self,
        revision: u64,
        namespace: EndpointNamespace,
    ) -> Result<(), EndpointPublicationError> {
        let _guard = self
            .publish_guard
            .lock()
            .map_err(|_| EndpointPublicationError::Poisoned)?;
        let current = self.current.load_full();
        if revision <= current.revision {
            return Err(EndpointPublicationError::StaleRevision {
                current: current.revision,
                proposed: revision,
            });
        }
        self.current.store(Arc::new(EndpointRevision {
            revision,
            namespace: Arc::new(namespace),
        }));
        Ok(())
    }
}

/// Failure to replace the endpoint application-edge publication.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum EndpointPublicationError {
    /// Publication revisions must increase strictly.
    #[error("endpoint revision {proposed} is not newer than current revision {current}")]
    StaleRevision {
        /// Current published revision.
        current: u64,
        /// Rejected revision.
        proposed: u64,
    },
    /// The control-side publication mutex was poisoned.
    #[error("endpoint publication lock is poisoned")]
    Poisoned,
}

#[cfg(test)]
mod tests {
    use neume_bus::{EndpointAccess, EndpointDescriptor, EndpointPath, EndpointValueKind};

    use super::*;

    fn namespace(path: &str) -> EndpointNamespace {
        EndpointNamespace::new(vec![
            EndpointDescriptor::new(
                path.parse::<EndpointPath>().unwrap(),
                "Test",
                EndpointValueKind::Trigger,
                EndpointAccess::WriteOnly,
            )
            .unwrap(),
        ])
        .unwrap()
    }

    #[test]
    fn replacement_is_atomic_and_strictly_monotonic() {
        let publication = EndpointPublication::new(namespace("/old"));
        let old = publication.snapshot();
        publication.publish(1, namespace("/new")).unwrap();
        let new = publication.snapshot();
        assert_eq!(old.revision(), 0);
        assert!(old.namespace().get(&"/old".parse().unwrap()).is_some());
        assert_eq!(new.revision(), 1);
        assert!(new.namespace().get(&"/new".parse().unwrap()).is_some());
        assert!(matches!(
            publication.publish(1, namespace("/stale")),
            Err(EndpointPublicationError::StaleRevision { .. })
        ));
    }
}
