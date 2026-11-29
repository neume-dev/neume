//! Transport-independent live application command, query, and subscription port.
//!
//! The application owns orchestration and optimistic revision preconditions.
//! The composition root, schedule, realization projections, session, endpoint
//! namespace, and runtime snapshot remain values from their existing owners.

use std::collections::{BTreeMap, VecDeque};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard};

use neume_app::ApplicationCompositionRoot;
use neume_app::document::{CompiledRevision, DocumentError, MAX_SOURCE_BYTES};
use neume_bus::{EndpointNamespace, EndpointPath, EndpointValue};
use neume_core::Ticks;
use neume_dsl::diagnostic::Diagnostic;
use neume_dsl::lifecycle::{HookPhase, HookPlan};
use neume_dsl::{Program, Schedule};
use neume_live::{
    EndpointOwnerFacts, EndpointPublication, EndpointPublicationError, LivePlugins, LiveRuntime,
    NamedTypedBus, PluginParameterOwner, ResolvedDeviceOwner, RuntimeSnapshot, Session,
    SessionLoadReceipt, SessionLoadStatus, from_program_with_scheduler, project_endpoint_namespace,
    write_endpoint_in_namespace,
};
use neume_realize::{
    DerivationInspectionProjection, OutputProvenance, RealizationResultInspectionProjection,
    project_derivation,
};
use neume_rt::AudioDeviceCatalog;
use neume_structure::{DiagramId, RealizationId};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::source_document::{
    ApplicationDocument, ApplicationDocumentChunk, ApplicationDocumentRead,
    ApplicationDocumentSnapshot, ApplicationSourceEdit, ApplicationSourceKind,
    MAX_DOCUMENT_READ_BYTES, MAX_SOURCE_LABEL_BYTES, RetainedSource, SourceMutation,
};

/// Application protocol major and minor version implemented by this build.
pub const APPLICATION_PROTOCOL_VERSION: ProtocolVersion = ProtocolVersion { major: 1, minor: 0 };
/// Maximum accepted in-memory source size.
pub const MAX_APPLICATION_SOURCE_BYTES: usize = MAX_SOURCE_BYTES;

/// Negotiated application protocol version.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProtocolVersion {
    /// Breaking protocol generation.
    pub major: u16,
    /// Additive protocol revision within a major generation.
    pub minor: u16,
}

/// Bounded retention and subscriber configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApplicationPortConfig {
    /// Maximum queued deltas retained independently for each subscriber.
    pub subscription_capacity: usize,
    /// Maximum recent deltas retained for catch-up queries.
    pub retained_delta_capacity: usize,
    /// Maximum simultaneously registered subscribers.
    pub maximum_subscribers: usize,
}

impl Default for ApplicationPortConfig {
    fn default() -> Self {
        Self {
            subscription_capacity: 64,
            retained_delta_capacity: 256,
            maximum_subscribers: 64,
        }
    }
}

impl ApplicationPortConfig {
    fn validate(self) -> Result<Self, ApplicationError> {
        if self.subscription_capacity == 0
            || self.retained_delta_capacity == 0
            || self.maximum_subscribers == 0
        {
            return Err(ApplicationError::InvalidConfiguration);
        }
        Ok(self)
    }
}

/// High-level mutation accepted by the live application boundary.
///
/// This is deliberately not `neume_live::runtime::Command`. Each variant is a
/// complete application use case and lowers through typed runtime methods.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case", deny_unknown_fields)]
pub enum ApplicationCommand {
    /// Load and compile a complete source document.
    LoadSource {
        /// Source path or stable editor label used for diagnostics and imports.
        label: String,
        /// Complete UTF-8 Neume source.
        source: String,
    },
    /// Replace the current source draft and try compiling it.
    EditSource {
        /// Complete UTF-8 Neume source after the edit.
        source: String,
    },
    /// Apply an atomic UTF-8 edit list to a pinned source draft and compile it.
    ApplySourceEdits {
        /// Exact document revision used to prepare every byte range.
        document_revision: u64,
        /// Nonoverlapping edits relative to that same revision.
        edits: Vec<ApplicationSourceEdit>,
    },
    /// Start transport through the existing bounded runtime admission path.
    Play,
    /// Stop transport through the existing bounded runtime admission path.
    Stop,
    /// Validate and write one owner-derived endpoint.
    WriteMappedEndpoint {
        /// Canonical endpoint identity from the current endpoint projection.
        path: EndpointPath,
        /// Transient value validated by the endpoint owner.
        value: EndpointValue,
    },
}

/// Revision-checked command envelope.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApplicationCommandEnvelope {
    /// Version selected by prior negotiation.
    pub version: ProtocolVersion,
    /// Exact application revision observed by the client.
    pub expected_revision: u64,
    /// High-level application operation.
    pub command: ApplicationCommand,
}

/// Successful command admission.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ApplicationCommandOutcome {
    /// The operation is visible at the returned application revision.
    Applied {
        /// Application revision after the operation. A byte-for-byte no-op retains it.
        revision: u64,
    },
    /// A prepared full reload awaits its audio-boundary receipt.
    Pending {
        /// Still-current application revision.
        revision: u64,
    },
}

/// Query and protocol capabilities of this application boundary.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ApplicationCapabilities {
    /// Supported protocol versions, newest first.
    pub versions: Vec<ProtocolVersion>,
    /// Stable high-level command names.
    pub commands: Vec<&'static str>,
    /// Stable query names.
    pub queries: Vec<&'static str>,
    /// Maximum per-subscriber pending delta count.
    pub subscription_capacity: usize,
    /// Maximum retained catch-up delta count.
    pub retained_delta_capacity: usize,
}

/// Diagnostic severity retained by the application query surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ApplicationDiagnosticSeverity {
    /// A committed lifecycle hook reported information.
    Info,
    /// Load completed with a non-fatal warning.
    Warning,
    /// The attempted revision was rejected and last-known-good state remains.
    Error,
}

/// One visible application diagnostic.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ApplicationDiagnostic {
    /// Diagnostic severity.
    pub severity: ApplicationDiagnosticSeverity,
    /// Owner or adapter explanation.
    pub message: String,
}

/// Owner-backed inspection of one scheduled structural segment.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ScheduledOwnerProjection {
    /// Source binding that owns the materialized plan.
    pub binding: String,
    /// Canonical position within that binding.
    pub position: usize,
    /// Binding-relative placement in owner ticks.
    pub offset_ticks: Ticks,
    /// Stable materialization-plan identity.
    pub plan_id: RealizationId,
    /// Existing selected-result projection consumed by CLI and TUI views.
    pub realization: RealizationResultInspectionProjection,
    /// Existing immutable derivation projection in owner order.
    pub derivation: Vec<DerivationInspectionProjection>,
    /// Exact output provenance retained by the owner plan.
    pub output_provenance: Vec<OutputProvenance>,
}

impl ScheduledOwnerProjection {
    /// Canonical selected concrete diagram, also the selected candidate
    /// identity exposed by the existing inspection surfaces.
    #[must_use]
    pub const fn candidate_diagram_id(&self) -> DiagramId {
        self.realization.diagram_id
    }
}

/// Currently loaded composition with its exact owner values.
#[derive(Clone, Debug)]
pub struct LoadedCompositionSnapshot {
    /// Source path or editor label.
    pub label: String,
    /// SHA-256 of the exact UTF-8 source.
    pub source_sha256: String,
    /// Parsed and import-resolved program owner.
    pub program: Arc<Program>,
    /// Package-aware scheduled owner value.
    pub schedule: Arc<Schedule>,
    /// Stable structural, candidate, derivation, and provenance identities.
    pub inspection: Vec<ScheduledOwnerProjection>,
}

/// One versioned in-process application snapshot.
#[derive(Clone, Debug)]
pub struct ApplicationSnapshot {
    /// Monotonic application revision used by mutation preconditions.
    pub revision: u64,
    /// Registry lineage selected by the one application composition root.
    pub registry: String,
    /// Frozen registry revision.
    pub registry_revision: u64,
    /// Loaded composition, when one has committed.
    pub loaded: Option<LoadedCompositionSnapshot>,
    /// Exact owner-defined runtime health snapshot.
    pub runtime: RuntimeSnapshot,
    /// Exact endpoint namespace revision visible to adapters.
    pub endpoint_revision: u64,
    /// Current diagnostics in publication order.
    pub diagnostics: Vec<ApplicationDiagnostic>,
}

/// Reason one application revision differs from its predecessor.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ApplicationDeltaKind {
    /// A complete source loaded and committed.
    SourceLoaded {
        /// Digest of the active source.
        source_sha256: String,
    },
    /// An edit compiled and committed over the active source.
    SourceEdited {
        /// Digest of the active source.
        source_sha256: String,
    },
    /// Transport play was admitted.
    Play,
    /// Transport stop was admitted.
    Stop,
    /// One canonical mapped endpoint write was admitted.
    EndpointWritten {
        /// Owner-derived endpoint identity.
        path: EndpointPath,
    },
    /// Diagnostics changed while last-known-good sound remained active.
    DiagnosticsChanged,
    /// A prepared source was rejected by the runtime before publication.
    SourceCommitRejected,
}

/// Compact version delta retained and delivered to subscribers.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ApplicationDelta {
    /// Revision required before this change.
    pub previous_revision: u64,
    /// Revision after this change.
    pub revision: u64,
    /// Change classification.
    pub change: ApplicationDeltaKind,
}

/// Observable status of a runtime-owned full reload receipt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RuntimeLoadStatus {
    /// The callback has not reached the commit boundary.
    Pending,
    /// The candidate committed atomically.
    Committed {
        /// Runtime session revision after commit.
        runtime_revision: u64,
    },
    /// The candidate did not become active.
    Rejected {
        /// Stable operator-facing reason.
        reason: String,
    },
}

/// Consumer-owned boundary from the application port into a live runtime.
///
/// `LiveRuntime` is the production implementation. Tests can supply a
/// deterministic implementation without constructing an audio device. The
/// trait exposes high-level operations only and never exposes or serializes
/// the callback command enum.
pub trait ApplicationRuntimeBoundary {
    /// Runtime-owned correlated full-reload receipt.
    type LoadReceipt;

    /// Exact runtime health owner projection.
    fn snapshot(&self) -> RuntimeSnapshot;
    /// Bounded control-side copy of the active session owner.
    fn session_snapshot(&self) -> Result<Session, String>;
    /// Admit transport play without blocking.
    fn try_play(&self) -> bool;
    /// Admit transport stop without blocking.
    fn try_stop(&self) -> bool;
    /// Validate and lower one endpoint write through existing owner methods.
    fn write_endpoint(
        &self,
        namespace: &EndpointNamespace,
        path: &EndpointPath,
        value: &EndpointValue,
    ) -> Result<(), String>;
    /// Prepare and admit one complete session replacement.
    fn admit_session_load(
        &self,
        session: Session,
        plugins: LivePlugins,
    ) -> Result<Self::LoadReceipt, String>;
    /// Poll the runtime-owned load receipt.
    fn load_status(&self, receipt: &Self::LoadReceipt) -> RuntimeLoadStatus;
}

impl ApplicationRuntimeBoundary for LiveRuntime {
    type LoadReceipt = SessionLoadReceipt;

    fn snapshot(&self) -> RuntimeSnapshot {
        self.snapshot()
    }

    fn session_snapshot(&self) -> Result<Session, String> {
        self.with_world(|session, _| session.clone())
            .ok_or_else(|| "live runtime session snapshot is unavailable".to_owned())
    }

    fn try_play(&self) -> bool {
        self.try_play()
    }

    fn try_stop(&self) -> bool {
        self.try_stop()
    }

    fn write_endpoint(
        &self,
        namespace: &EndpointNamespace,
        path: &EndpointPath,
        value: &EndpointValue,
    ) -> Result<(), String> {
        write_endpoint_in_namespace(self, namespace, path, value).map_err(|error| error.to_string())
    }

    fn admit_session_load(
        &self,
        session: Session,
        plugins: LivePlugins,
    ) -> Result<Self::LoadReceipt, String> {
        let prepared = self
            .prepare_session_load(session, plugins, None)
            .map_err(|error| error.to_string())?;
        self.commit_session_load(prepared)
            .map_err(|error| error.to_string())
    }

    fn load_status(&self, receipt: &Self::LoadReceipt) -> RuntimeLoadStatus {
        match receipt.status() {
            SessionLoadStatus::Pending => RuntimeLoadStatus::Pending,
            SessionLoadStatus::Committed => RuntimeLoadStatus::Committed {
                runtime_revision: receipt.committed_revision().unwrap_or(0),
            },
            status => RuntimeLoadStatus::Rejected {
                reason: format!("runtime session load ended with {status:?}"),
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SourceChangeKind {
    Load,
    Edit,
}

struct CandidateComposition {
    change: SourceChangeKind,
    loaded: LoadedCompositionSnapshot,
    namespace: EndpointNamespace,
    session: Session,
    plugins: LivePlugins,
    diagnostics: Vec<ApplicationDiagnostic>,
    hooks: HookPlan,
}

enum CandidateError {
    Diagnostic(Box<Diagnostic>),
    Other(String),
}

impl CandidateError {
    fn diagnostic(diagnostic: Diagnostic) -> Self {
        Self::Diagnostic(Box::new(diagnostic))
    }
}

struct PendingComposition<L> {
    change: SourceChangeKind,
    loaded: LoadedCompositionSnapshot,
    namespace: EndpointNamespace,
    diagnostics: Vec<ApplicationDiagnostic>,
    hooks: HookPlan,
    compiled: CompiledRevision,
    receipt: L,
}

struct ApplicationState<L> {
    revision: u64,
    document: ApplicationDocument,
    loaded: Option<LoadedCompositionSnapshot>,
    diagnostics: Vec<ApplicationDiagnostic>,
    pending: Option<PendingComposition<L>>,
    deltas: VecDeque<ApplicationDelta>,
}

struct SubscriberState {
    sender: SyncSender<ApplicationDelta>,
    report: Arc<SubscriptionReportState>,
}

#[derive(Default)]
struct SubscriptionReportState {
    dropped_updates: AtomicU64,
    disconnected: AtomicBool,
}

/// Bounded subscription health report.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct SubscriptionReport {
    /// Deltas dropped because this subscriber's finite queue was full.
    pub dropped_updates: u64,
    /// Whether the application observed the receiver as disconnected.
    pub disconnected: bool,
}

/// Pull handle for one bounded application subscription.
pub struct ApplicationSubscription {
    id: u64,
    receiver: Receiver<ApplicationDelta>,
    report: Arc<SubscriptionReportState>,
}

impl ApplicationSubscription {
    /// Stable process-local subscription identity.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Receive one queued delta without blocking.
    pub fn try_recv(&self) -> Result<ApplicationDelta, TryRecvError> {
        self.receiver.try_recv()
    }

    /// Observe bounded-queue drops and disconnect detection.
    #[must_use]
    pub fn report(&self) -> SubscriptionReport {
        SubscriptionReport {
            dropped_updates: self.report.dropped_updates.load(Ordering::Acquire),
            disconnected: self.report.disconnected.load(Ordering::Acquire),
        }
    }
}

/// The single in-process live application command, query, and subscription
/// boundary.
pub struct LiveApplicationPort<R: ApplicationRuntimeBoundary> {
    composition: Arc<ApplicationCompositionRoot>,
    runtime: R,
    audio_catalog: AudioDeviceCatalog,
    endpoint_publication: Arc<EndpointPublication>,
    config: ApplicationPortConfig,
    command_gate: Mutex<()>,
    state: Mutex<ApplicationState<R::LoadReceipt>>,
    subscribers: Mutex<BTreeMap<u64, SubscriberState>>,
    next_subscriber_id: AtomicU64,
}

impl<R: ApplicationRuntimeBoundary> LiveApplicationPort<R> {
    /// Attach the application port to one runtime and one endpoint
    /// publication. The runtime is expected to begin in an idle session; the
    /// first `load_source` command installs the first composition.
    pub fn new(
        composition: Arc<ApplicationCompositionRoot>,
        runtime: R,
        audio_catalog: AudioDeviceCatalog,
        endpoint_publication: Arc<EndpointPublication>,
        config: ApplicationPortConfig,
    ) -> Result<Self, ApplicationError> {
        let config = config.validate()?;
        let revision = endpoint_publication.snapshot().revision();
        Ok(Self {
            composition,
            runtime,
            audio_catalog,
            endpoint_publication,
            config,
            command_gate: Mutex::new(()),
            state: Mutex::new(ApplicationState {
                revision,
                document: ApplicationDocument::default(),
                loaded: None,
                diagnostics: Vec::new(),
                pending: None,
                deltas: VecDeque::with_capacity(config.retained_delta_capacity),
            }),
            subscribers: Mutex::new(BTreeMap::new()),
            next_subscriber_id: AtomicU64::new(1),
        })
    }

    /// Borrow the concrete runtime boundary selected by the host.
    #[must_use]
    pub const fn runtime(&self) -> &R {
        &self.runtime
    }

    /// Negotiate the newest mutually supported protocol version.
    pub fn negotiate(
        &self,
        offered: &[ProtocolVersion],
    ) -> Result<ProtocolVersion, ApplicationError> {
        offered
            .iter()
            .copied()
            .filter(|version| {
                version.major == APPLICATION_PROTOCOL_VERSION.major
                    && version.minor == APPLICATION_PROTOCOL_VERSION.minor
            })
            .max()
            .ok_or(ApplicationError::UnsupportedProtocolVersion)
    }

    /// Return stable high-level capabilities and finite queue limits.
    #[must_use]
    pub fn capabilities(&self) -> ApplicationCapabilities {
        ApplicationCapabilities {
            versions: vec![APPLICATION_PROTOCOL_VERSION],
            commands: vec![
                "load_source",
                "edit_source",
                "apply_source_edits",
                "play",
                "stop",
                "write_mapped_endpoint",
            ],
            queries: vec![
                "snapshot",
                "capabilities",
                "diagnostics",
                "document",
                "document_text",
                "endpoints",
                "deltas",
            ],
            subscription_capacity: self.config.subscription_capacity,
            retained_delta_capacity: self.config.retained_delta_capacity,
        }
    }

    /// Execute one revision-checked high-level command.
    pub fn execute(
        &self,
        envelope: ApplicationCommandEnvelope,
    ) -> Result<ApplicationCommandOutcome, ApplicationError> {
        Self::require_version(envelope.version)?;
        let _gate = self.lock_gate()?;
        self.refresh_pending_locked()?;
        {
            let state = self.lock_state()?;
            if envelope.expected_revision != state.revision {
                return Err(ApplicationError::StaleRevision {
                    expected: envelope.expected_revision,
                    current: state.revision,
                });
            }
            if state.pending.is_some() {
                return Err(ApplicationError::LoadPending {
                    revision: state.revision,
                });
            }
        }

        match envelope.command {
            ApplicationCommand::LoadSource { label, source } => {
                self.admit_source(SourceMutation::Load { label, source })
            }
            ApplicationCommand::EditSource { source } => {
                self.admit_source(SourceMutation::Replace(source))
            }
            ApplicationCommand::ApplySourceEdits {
                document_revision,
                edits,
            } => self.admit_source(SourceMutation::Apply {
                document_revision,
                edits,
            }),
            ApplicationCommand::Play => {
                if !self.runtime.try_play() {
                    return Err(ApplicationError::RuntimeSaturated);
                }
                let revision = self.commit_delta(ApplicationDeltaKind::Play)?;
                Ok(ApplicationCommandOutcome::Applied { revision })
            }
            ApplicationCommand::Stop => {
                if !self.runtime.try_stop() {
                    return Err(ApplicationError::RuntimeSaturated);
                }
                let revision = self.commit_delta(ApplicationDeltaKind::Stop)?;
                Ok(ApplicationCommandOutcome::Applied { revision })
            }
            ApplicationCommand::WriteMappedEndpoint { path, value } => {
                let publication = self.endpoint_publication.snapshot();
                self.runtime
                    .write_endpoint(publication.namespace(), &path, &value)
                    .map_err(ApplicationError::Runtime)?;
                let revision = self.commit_delta(ApplicationDeltaKind::EndpointWritten { path })?;
                Ok(ApplicationCommandOutcome::Applied { revision })
            }
        }
    }

    /// Poll a pending runtime receipt and publish a terminal application
    /// revision if the callback has completed it.
    pub fn refresh(&self) -> Result<Option<ApplicationDelta>, ApplicationError> {
        let _gate = self.lock_gate()?;
        self.refresh_pending_locked()
    }

    /// Read one complete versioned owner-backed snapshot.
    pub fn snapshot(
        &self,
        version: ProtocolVersion,
    ) -> Result<ApplicationSnapshot, ApplicationError> {
        Self::require_version(version)?;
        let _gate = self.lock_gate()?;
        self.refresh_pending_locked()?;
        let state = self.lock_state()?;
        let packages = self.composition.packages();
        let endpoint_revision = self.endpoint_publication.snapshot().revision();
        Ok(ApplicationSnapshot {
            revision: state.revision,
            registry: packages.id().as_str().to_owned(),
            registry_revision: packages.revision(),
            loaded: state.loaded.clone(),
            runtime: self.runtime.snapshot(),
            endpoint_revision,
            diagnostics: state.diagnostics.clone(),
        })
    }

    /// Read bounded metadata for the current, compiled, and sounding source.
    pub fn document(
        &self,
        version: ProtocolVersion,
    ) -> Result<ApplicationDocumentSnapshot, ApplicationError> {
        Self::require_version(version)?;
        let _gate = self.lock_gate()?;
        self.refresh_pending_locked()?;
        let state = self.lock_state()?;
        Ok(state.document.snapshot(state.revision))
    }

    /// Read one bounded UTF-8 chunk pinned to a retained source revision.
    pub fn document_text(
        &self,
        version: ProtocolVersion,
        request: ApplicationDocumentRead,
    ) -> Result<ApplicationDocumentChunk, ApplicationError> {
        Self::require_version(version)?;
        let _gate = self.lock_gate()?;
        self.refresh_pending_locked()?;
        self.lock_state()?.document.read(request)
    }

    /// Return current diagnostics without copying semantic values.
    pub fn diagnostics(
        &self,
        version: ProtocolVersion,
    ) -> Result<Vec<ApplicationDiagnostic>, ApplicationError> {
        Ok(self.snapshot(version)?.diagnostics)
    }

    /// Return the exact immutable endpoint publication visible to adapters.
    pub fn endpoint_snapshot(
        &self,
        version: ProtocolVersion,
    ) -> Result<Arc<neume_live::EndpointRevision>, ApplicationError> {
        Self::require_version(version)?;
        let _gate = self.lock_gate()?;
        self.refresh_pending_locked()?;
        Ok(self.endpoint_publication.snapshot())
    }

    /// Return retained deltas newer than `after_revision`.
    pub fn deltas_after(
        &self,
        version: ProtocolVersion,
        after_revision: u64,
    ) -> Result<Vec<ApplicationDelta>, ApplicationError> {
        Self::require_version(version)?;
        let _gate = self.lock_gate()?;
        self.refresh_pending_locked()?;
        let state = self.lock_state()?;
        retained_deltas_after(&state, after_revision)
    }

    /// Register one bounded subscriber and seed it with retained deltas.
    pub fn subscribe(
        &self,
        version: ProtocolVersion,
        after_revision: u64,
    ) -> Result<ApplicationSubscription, ApplicationError> {
        Self::require_version(version)?;
        let _gate = self.lock_gate()?;
        self.refresh_pending_locked()?;
        let retained = {
            let state = self.lock_state()?;
            retained_deltas_after(&state, after_revision)?
        };
        if retained.len() > self.config.subscription_capacity {
            return Err(ApplicationError::SubscriptionBacklogTooLarge {
                available: retained.len(),
                capacity: self.config.subscription_capacity,
            });
        }
        let mut subscribers = self
            .subscribers
            .lock()
            .map_err(|_| ApplicationError::StateUnavailable)?;
        if subscribers.len() >= self.config.maximum_subscribers {
            return Err(ApplicationError::SubscriberLimit {
                limit: self.config.maximum_subscribers,
            });
        }
        let id = self.next_subscriber_id.fetch_add(1, Ordering::Relaxed);
        let (sender, receiver) = sync_channel(self.config.subscription_capacity);
        for delta in retained {
            sender
                .try_send(delta)
                .expect("retained count was checked against subscriber capacity");
        }
        let report = Arc::new(SubscriptionReportState::default());
        subscribers.insert(
            id,
            SubscriberState {
                sender,
                report: Arc::clone(&report),
            },
        );
        Ok(ApplicationSubscription {
            id,
            receiver,
            report,
        })
    }

    /// Remove one process-local subscriber and release its bounded queue slot.
    pub fn unsubscribe(
        &self,
        version: ProtocolVersion,
        subscription_id: u64,
    ) -> Result<bool, ApplicationError> {
        Self::require_version(version)?;
        Ok(self
            .subscribers
            .lock()
            .map_err(|_| ApplicationError::StateUnavailable)?
            .remove(&subscription_id)
            .is_some())
    }

    fn admit_source(
        &self,
        mutation: SourceMutation,
    ) -> Result<ApplicationCommandOutcome, ApplicationError> {
        let change = if matches!(&mutation, SourceMutation::Load { .. }) {
            SourceChangeKind::Load
        } else {
            SourceChangeKind::Edit
        };
        let whole_source = !matches!(&mutation, SourceMutation::Apply { .. });
        let draft = {
            let mut state = self.lock_state()?;
            next_revision(state.revision)?;
            state.document.start_compile(mutation)
        };
        let draft = match draft {
            Ok(Some(draft)) => draft,
            Ok(None) => {
                return Ok(ApplicationCommandOutcome::Applied {
                    revision: self.lock_state()?.revision,
                });
            }
            Err(
                error @ (ApplicationError::InvalidSourceLabel
                | ApplicationError::Document(DocumentError::SourceTooLarge)),
            ) if whole_source => {
                let diagnostic = error.to_string();
                let revision = self.publish_diagnostic(
                    ApplicationDiagnosticSeverity::Error,
                    diagnostic.clone(),
                    ApplicationDeltaKind::DiagnosticsChanged,
                )?;
                return Err(ApplicationError::SourceRejected {
                    revision,
                    diagnostic,
                });
            }
            Err(error) => return Err(error),
        };
        let candidate = match self.compile_candidate(change, &draft) {
            Ok(candidate) => candidate,
            Err(error) => {
                let (message, source_diagnostic) = match error {
                    CandidateError::Diagnostic(diagnostic) => {
                        (diagnostic.render(), Some(*diagnostic))
                    }
                    CandidateError::Other(message) => (message, None),
                };
                self.lock_state()?
                    .document
                    .reject_compile(&draft, source_diagnostic);
                let revision = self.publish_diagnostic(
                    ApplicationDiagnosticSeverity::Error,
                    message.clone(),
                    ApplicationDeltaKind::DiagnosticsChanged,
                )?;
                return Err(ApplicationError::SourceRejected {
                    revision,
                    diagnostic: message,
                });
            }
        };
        let compiled = self.lock_state()?.document.retain_compiled(draft)?;
        let receipt = match self
            .runtime
            .admit_session_load(candidate.session, candidate.plugins)
        {
            Ok(receipt) => receipt,
            Err(reason) => {
                let revision = self.publish_diagnostic(
                    ApplicationDiagnosticSeverity::Error,
                    reason.clone(),
                    ApplicationDeltaKind::SourceCommitRejected,
                )?;
                return Err(ApplicationError::SourceRejected {
                    revision,
                    diagnostic: reason,
                });
            }
        };
        {
            let mut state = self.lock_state()?;
            state.pending = Some(PendingComposition {
                change: candidate.change,
                loaded: candidate.loaded,
                namespace: candidate.namespace,
                diagnostics: candidate.diagnostics,
                hooks: candidate.hooks,
                compiled,
                receipt,
            });
        }
        if let Some(delta) = self.refresh_pending_locked()? {
            Ok(ApplicationCommandOutcome::Applied {
                revision: delta.revision,
            })
        } else {
            Ok(ApplicationCommandOutcome::Pending {
                revision: self.lock_state()?.revision,
            })
        }
    }

    fn compile_candidate(
        &self,
        change: SourceChangeKind,
        draft: &RetainedSource,
    ) -> Result<CandidateComposition, CandidateError> {
        let label = draft.label.as_ref();
        let source = draft.text.as_ref();
        let parsed = neume_dsl::parse(source).map_err(|error| {
            CandidateError::diagnostic(Diagnostic::from_walk_error(&error, source, label))
        })?;
        let base = Path::new(label).parent().unwrap_or_else(|| Path::new("."));
        let program = neume_dsl::resolver::resolve_imports(&parsed, base)
            .map_err(|error| CandidateError::Other(format!("import resolution failed: {error}")))?;
        let traced = self
            .composition
            .schedule_traced(&program)
            .map_err(|error| {
                CandidateError::diagnostic(Diagnostic::from_schedule_error(
                    &error,
                    Some(&program),
                    source,
                    label,
                ))
            })?;
        let schedule = traced.schedule;
        let mut session = from_program_with_scheduler(&program, label, |_| Ok(schedule.clone()))
            .map_err(|error| CandidateError::Other(error.to_string()))?;
        let phases = match change {
            SourceChangeKind::Load => &[HookPhase::Compile, HookPhase::Load][..],
            SourceChangeKind::Edit => &[HookPhase::Compile][..],
        };
        let hooks = HookPlan::stage(&program, phases).map_err(|error| {
            CandidateError::diagnostic(Diagnostic::from_hook_error(&error, source, label))
        })?;
        let plugins = neume_live::live_plugins::from_program(&program, &mut session);
        let diagnostics = plugins
            .diagnostics
            .iter()
            .map(|diagnostic| ApplicationDiagnostic {
                severity: ApplicationDiagnosticSeverity::Warning,
                message: diagnostic.summary(),
            })
            .collect();
        let namespace =
            project_candidate_namespace(&session, &plugins, &program, &self.audio_catalog)
                .map_err(|error| CandidateError::Other(error.to_string()))?;
        let inspection = project_schedule(&schedule);
        Ok(CandidateComposition {
            change,
            loaded: LoadedCompositionSnapshot {
                label: label.to_owned(),
                source_sha256: draft.digest.to_string(),
                program: Arc::new(program),
                schedule: Arc::new(schedule),
                inspection,
            },
            namespace,
            session,
            plugins,
            diagnostics,
            hooks,
        })
    }

    fn refresh_pending_locked(&self) -> Result<Option<ApplicationDelta>, ApplicationError> {
        let status = {
            let state = self.lock_state()?;
            state
                .pending
                .as_ref()
                .map(|pending| self.runtime.load_status(&pending.receipt))
        };
        let Some(status) = status else {
            return Ok(None);
        };
        match status {
            RuntimeLoadStatus::Pending => Ok(None),
            RuntimeLoadStatus::Committed { runtime_revision } => {
                let (delta, namespace) = {
                    let mut state = self.lock_state()?;
                    let pending = state
                        .pending
                        .take()
                        .expect("polled pending receipt remains installed");
                    let previous_revision = state.revision;
                    let revision = next_revision(state.revision)?;
                    state
                        .document
                        .mark_sounding(pending.compiled, runtime_revision)?;
                    state.revision = revision;
                    let change = match pending.change {
                        SourceChangeKind::Load => ApplicationDeltaKind::SourceLoaded {
                            source_sha256: pending.loaded.source_sha256.clone(),
                        },
                        SourceChangeKind::Edit => ApplicationDeltaKind::SourceEdited {
                            source_sha256: pending.loaded.source_sha256.clone(),
                        },
                    };
                    state.loaded = Some(pending.loaded);
                    state.diagnostics = pending.diagnostics;
                    pending.hooks.emit(|phase, message| {
                        state.diagnostics.push(ApplicationDiagnostic {
                            severity: ApplicationDiagnosticSeverity::Info,
                            message: format!("{phase}: {message}"),
                        });
                    });
                    let delta = ApplicationDelta {
                        previous_revision,
                        revision: state.revision,
                        change,
                    };
                    retain_delta(&mut state.deltas, delta.clone(), self.config);
                    (delta, pending.namespace)
                };
                let endpoint_revision =
                    next_revision(self.endpoint_publication.snapshot().revision())?;
                self.endpoint_publication
                    .publish(endpoint_revision, namespace)
                    .map_err(ApplicationError::EndpointPublication)?;
                self.broadcast(&delta)?;
                Ok(Some(delta))
            }
            RuntimeLoadStatus::Rejected { reason } => {
                {
                    let mut state = self.lock_state()?;
                    state.pending = None;
                }
                let revision = self.publish_diagnostic(
                    ApplicationDiagnosticSeverity::Error,
                    reason,
                    ApplicationDeltaKind::SourceCommitRejected,
                )?;
                let delta = self
                    .lock_state()?
                    .deltas
                    .back()
                    .cloned()
                    .expect("diagnostic publication retains its delta");
                debug_assert_eq!(revision, delta.revision);
                Ok(Some(delta))
            }
        }
    }

    fn publish_diagnostic(
        &self,
        severity: ApplicationDiagnosticSeverity,
        message: String,
        change: ApplicationDeltaKind,
    ) -> Result<u64, ApplicationError> {
        let delta = {
            let mut state = self.lock_state()?;
            let previous_revision = state.revision;
            state.revision = next_revision(state.revision)?;
            state.diagnostics = vec![ApplicationDiagnostic { severity, message }];
            let delta = ApplicationDelta {
                previous_revision,
                revision: state.revision,
                change,
            };
            retain_delta(&mut state.deltas, delta.clone(), self.config);
            delta
        };
        self.broadcast(&delta)?;
        Ok(delta.revision)
    }

    fn commit_delta(&self, change: ApplicationDeltaKind) -> Result<u64, ApplicationError> {
        let delta = {
            let mut state = self.lock_state()?;
            let previous_revision = state.revision;
            state.revision = next_revision(state.revision)?;
            let delta = ApplicationDelta {
                previous_revision,
                revision: state.revision,
                change,
            };
            retain_delta(&mut state.deltas, delta.clone(), self.config);
            delta
        };
        self.broadcast(&delta)?;
        Ok(delta.revision)
    }

    fn broadcast(&self, delta: &ApplicationDelta) -> Result<(), ApplicationError> {
        let mut subscribers = self
            .subscribers
            .lock()
            .map_err(|_| ApplicationError::StateUnavailable)?;
        subscribers.retain(
            |_, subscriber| match subscriber.sender.try_send(delta.clone()) {
                Ok(()) => true,
                Err(TrySendError::Full(_)) => {
                    subscriber
                        .report
                        .dropped_updates
                        .fetch_add(1, Ordering::Relaxed);
                    true
                }
                Err(TrySendError::Disconnected(_)) => {
                    subscriber
                        .report
                        .disconnected
                        .store(true, Ordering::Release);
                    false
                }
            },
        );
        Ok(())
    }

    fn require_version(version: ProtocolVersion) -> Result<(), ApplicationError> {
        if version == APPLICATION_PROTOCOL_VERSION {
            Ok(())
        } else {
            Err(ApplicationError::UnsupportedProtocolVersion)
        }
    }

    fn lock_gate(&self) -> Result<MutexGuard<'_, ()>, ApplicationError> {
        self.command_gate
            .lock()
            .map_err(|_| ApplicationError::StateUnavailable)
    }

    fn lock_state(
        &self,
    ) -> Result<MutexGuard<'_, ApplicationState<R::LoadReceipt>>, ApplicationError> {
        self.state
            .lock()
            .map_err(|_| ApplicationError::StateUnavailable)
    }
}

fn project_candidate_namespace(
    session: &Session,
    plugins: &LivePlugins,
    program: &Program,
    audio_catalog: &AudioDeviceCatalog,
) -> Result<EndpointNamespace, neume_live::EndpointProjectionError> {
    let parameter_storage = plugins
        .instruments
        .iter()
        .enumerate()
        .filter_map(|(index, plugin)| {
            plugin.as_ref().and_then(|plugin| {
                session
                    .tracks
                    .get(index)
                    .map(|track| (track.name.clone(), plugin.params()))
            })
        })
        .collect::<Vec<_>>();
    let plugin_parameters = parameter_storage
        .iter()
        .map(|(track_name, parameters)| PluginParameterOwner {
            track_name,
            parameters,
        })
        .collect::<Vec<_>>();
    let typed_buses: [NamedTypedBus<'_>; 0] = [];
    let resolved_devices: [ResolvedDeviceOwner<'_>; 0] = [];
    project_endpoint_namespace(&EndpointOwnerFacts {
        session,
        typed_buses: &typed_buses,
        plugin_parameters: &plugin_parameters,
        resolved_devices: &resolved_devices,
        program,
        audio_catalog,
    })
}

/// Project exact owner-backed identities from a package-aware schedule.
#[must_use]
pub fn project_schedule(schedule: &Schedule) -> Vec<ScheduledOwnerProjection> {
    schedule
        .materializations
        .iter()
        .flat_map(|(binding, materialization)| {
            materialization
                .segments()
                .iter()
                .enumerate()
                .map(move |(position, segment)| {
                    let plan = segment.plan();
                    let realization = plan.realization();
                    ScheduledOwnerProjection {
                        binding: binding.clone(),
                        position,
                        offset_ticks: segment.offset_ticks(),
                        plan_id: plan.id(),
                        realization: RealizationResultInspectionProjection::from(realization),
                        derivation: project_derivation(realization),
                        output_provenance: plan.provenance().to_vec(),
                    }
                })
        })
        .collect()
}

fn retained_deltas_after<L>(
    state: &ApplicationState<L>,
    after_revision: u64,
) -> Result<Vec<ApplicationDelta>, ApplicationError> {
    if after_revision > state.revision {
        return Err(ApplicationError::FutureRevision {
            requested: after_revision,
            current: state.revision,
        });
    }
    if let Some(oldest) = state.deltas.front()
        && after_revision < oldest.previous_revision
    {
        return Err(ApplicationError::DeltaGap {
            requested: after_revision,
            oldest_available: oldest.previous_revision,
        });
    }
    Ok(state
        .deltas
        .iter()
        .filter(|delta| delta.revision > after_revision)
        .cloned()
        .collect())
}

fn retain_delta(
    deltas: &mut VecDeque<ApplicationDelta>,
    delta: ApplicationDelta,
    config: ApplicationPortConfig,
) {
    if deltas.len() == config.retained_delta_capacity {
        deltas.pop_front();
    }
    deltas.push_back(delta);
}

fn next_revision(revision: u64) -> Result<u64, ApplicationError> {
    revision
        .checked_add(1)
        .ok_or(ApplicationError::RevisionExhausted)
}

pub(crate) fn sha256(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut encoded = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(encoded, "{byte:02x}");
    }
    encoded
}

/// Application boundary failure.
#[derive(Debug, Error)]
pub enum ApplicationError {
    /// A configured finite bound was zero.
    #[error("application port capacities must be greater than zero")]
    InvalidConfiguration,
    /// Client and server have no compatible protocol version.
    #[error("unsupported live application protocol version")]
    UnsupportedProtocolVersion,
    /// The client wrote against an obsolete application revision.
    #[error("stale application revision {expected}; current revision is {current}")]
    StaleRevision {
        /// Client precondition.
        expected: u64,
        /// Current application revision.
        current: u64,
    },
    /// Another full source replacement is awaiting its callback receipt.
    #[error("a source load is already pending at application revision {revision}")]
    LoadPending {
        /// Current application revision.
        revision: u64,
    },
    /// Edit requires a source draft identity.
    #[error("no composition is loaded")]
    NoLoadedComposition,
    /// Labels must be bounded and printable for diagnostic and import use.
    #[error(
        "source label must be nonempty, free of control characters, and at most {MAX_SOURCE_LABEL_BYTES} bytes"
    )]
    InvalidSourceLabel,
    /// An edit or pinned text read refers to a different source revision.
    #[error("stale document revision {expected}; retained document revision is {current}")]
    StaleDocumentRevision {
        /// Source revision supplied by the caller.
        expected: u64,
        /// Source revision currently retained for the requested view.
        current: u64,
    },
    /// The shared source owner rejected a document mutation or range.
    #[error(transparent)]
    Document(#[from] DocumentError),
    /// The requested source has not reached the selected lifecycle phase.
    #[error("no source is retained for document view {0:?}")]
    SourceVersionUnavailable(ApplicationSourceKind),
    /// UTF-8 source text reads use a small bounded response.
    #[error("document read limit must be within 4..={MAX_DOCUMENT_READ_BYTES} bytes")]
    InvalidDocumentReadSize,
    /// Parse, import, schedule, session, plugin, or endpoint preparation failed.
    #[error("source revision {revision} was rejected: {diagnostic}")]
    SourceRejected {
        /// New diagnostic publication revision.
        revision: u64,
        /// Complete diagnostic text.
        diagnostic: String,
    },
    /// The runtime's finite command queue rejected an ordinary mutation.
    #[error("live runtime command queue is saturated")]
    RuntimeSaturated,
    /// The typed runtime boundary rejected an operation.
    #[error("live runtime rejected application operation: {0}")]
    Runtime(String),
    /// A catch-up query requested a revision already evicted from retention.
    #[error(
        "revision {requested} is older than the oldest retained predecessor {oldest_available}"
    )]
    DeltaGap {
        /// Requested predecessor.
        requested: u64,
        /// Oldest predecessor still retained.
        oldest_available: u64,
    },
    /// A query named a revision newer than the application.
    #[error("revision {requested} is newer than current revision {current}")]
    FutureRevision {
        /// Requested revision.
        requested: u64,
        /// Current application revision.
        current: u64,
    },
    /// Initial catch-up data would overflow a new subscriber immediately.
    #[error("subscription backlog has {available} deltas, exceeding capacity {capacity}")]
    SubscriptionBacklogTooLarge {
        /// Retained deltas needing delivery.
        available: usize,
        /// Per-subscriber queue capacity.
        capacity: usize,
    },
    /// Subscriber registry is full.
    #[error("application subscriber limit {limit} reached")]
    SubscriberLimit {
        /// Configured maximum.
        limit: usize,
    },
    /// Endpoint projection publication failed.
    #[error(transparent)]
    EndpointPublication(EndpointPublicationError),
    /// A monotonic application counter exhausted `u64`.
    #[error("application revision space is exhausted")]
    RevisionExhausted,
    /// A control-side synchronization primitive was poisoned.
    #[error("live application state is unavailable")]
    StateUnavailable,
}

impl ApplicationError {
    /// Current retained source revision carried by stale document errors.
    #[must_use]
    pub const fn current_document_revision(&self) -> Option<u64> {
        match self {
            Self::StaleDocumentRevision { current, .. } => Some(*current),
            _ => None,
        }
    }

    /// Current application revision carried by errors that publish or compare
    /// a revision.
    #[must_use]
    pub const fn current_revision(&self) -> Option<u64> {
        match self {
            Self::StaleRevision { current, .. } | Self::FutureRevision { current, .. } => {
                Some(*current)
            }
            Self::LoadPending { revision } | Self::SourceRejected { revision, .. } => {
                Some(*revision)
            }
            _ => None,
        }
    }
}
