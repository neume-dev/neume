//! Control-side audio fault classification and recovery authorization.
//!
//! This module does not open devices. It evaluates the existing immutable
//! [`AudioOpenPlan`](crate::AudioOpenPlan) against factual catalog snapshots,
//! pins operator approval to one incident and one complete candidate plan,
//! and produces a structured gap report after the existing transactional
//! opener succeeds.

use serde::{Deserialize, Serialize};

use crate::{
    AudioAvailability, AudioDeviceCatalog, AudioDirection, AudioIdentityStability,
    AudioNegotiationReport, AudioOpenPlan, PreparedAudioEndpoint,
};

/// Why the control side entered recovery.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioFaultKind {
    /// The output backend invoked its stream error callback.
    OutputStreamFailed,
    /// The input backend invoked its stream error callback.
    InputStreamFailed,
    /// Catalog polling found that an endpoint in the active plan disappeared.
    DeviceDisappeared,
    /// The persistent identity remains, but the exact active configuration is
    /// no longer advertised.
    ConfigurationChanged,
}

/// Direction and persistent identity of one absent endpoint.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MissingAudioEndpoint {
    /// Stream direction expected by the active plan.
    pub direction: AudioDirection,
    /// Backend name from the persistent identity.
    pub backend: String,
    /// Backend-owned persistent device identifier.
    pub backend_device_id: String,
}

/// Result of checking the retained exact plan against one catalog snapshot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum AudioRecoveryProbe {
    /// Every original identity and configuration is available again.
    ExactReopenReady,
    /// At least one original persistent device is absent or unavailable.
    DeviceAbsent {
        /// Missing endpoints, in output then input order.
        endpoints: Vec<MissingAudioEndpoint>,
        /// Other available persistent devices in the affected backends.
        /// Their presence is reported only. They are never selected here.
        available_replacements: usize,
    },
    /// The original identity exists, but its exact configuration no longer
    /// validates.
    ConfigurationChanged {
        /// Field-specific diagnostic from the existing profile validator.
        diagnostic: String,
    },
}

impl AudioRecoveryProbe {
    /// Whether the original plan can be reopened without any changed facts.
    #[must_use]
    pub const fn exact_reopen_ready(&self) -> bool {
        matches!(self, Self::ExactReopenReady)
    }
}

/// One active recovery incident.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioFaultIncident {
    /// Monotonic per-runtime correlation identity.
    pub id: u64,
    /// Fault source that first opened the incident.
    pub kind: AudioFaultKind,
    /// Runtime-relative monotonic timestamp.
    pub detected_at_ns: u64,
    /// Whether transport was rolling when recovery stopped it.
    pub transport_was_playing: bool,
    /// Exact requested and negotiated facts that failed.
    pub expected: AudioNegotiationReport,
}

/// An explicit operator decision permitting one complete changed plan.
///
/// Applications should construct this value only in direct response to an
/// operator accepting the displayed candidate. The incident identity and
/// complete plan prevent approval from leaking into a later fault or a
/// different fallback.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioRecoveryApproval {
    incident_id: u64,
    candidate: AudioOpenPlan,
}

impl AudioRecoveryApproval {
    /// Bind explicit approval to one incident and one displayed candidate.
    #[must_use]
    pub fn for_candidate(incident: &AudioFaultIncident, candidate: &AudioOpenPlan) -> Self {
        Self {
            incident_id: incident.id,
            candidate: candidate.clone(),
        }
    }
}

/// A plan authorized for physical preparation on the control side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioRecoveryPermit {
    incident_id: u64,
    candidate: AudioOpenPlan,
    operator_approved_change: bool,
}

impl AudioRecoveryPermit {
    /// Complete immutable plan that may be passed to the existing opener.
    #[must_use]
    pub fn plan(&self) -> &AudioOpenPlan {
        &self.candidate
    }

    /// Whether this permit crosses changed configuration or fallback facts.
    #[must_use]
    pub const fn operator_approved_change(&self) -> bool {
        self.operator_approved_change
    }
}

/// Runtime facts attached after a prepared stream transaction succeeds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AudioRecoveryCompletion {
    /// Runtime-relative monotonic completion timestamp.
    pub recovered_at_ns: u64,
    /// Transport tick captured before silencing.
    pub transport_tick_before: i64,
    /// Transport tick observed after stream replacement.
    pub transport_tick_after: i64,
    /// Session revision captured before silencing.
    pub session_revision_before: u64,
    /// Session revision observed after replacement.
    pub session_revision_after: u64,
    /// Commands observed and discarded before the report evidence horizon.
    pub stale_commands_discarded_before_report: usize,
    /// Input events observed and discarded before the report evidence horizon.
    pub stale_input_events_discarded_before_report: usize,
    /// Internal, plugin, and external note-silencing paths were armed.
    pub notes_silenced: bool,
    /// Transport was deliberately resumed after exact recovery.
    pub transport_resumed: bool,
}

/// Correlated, serializable evidence for one completed recovery gap.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioRecoveryReport {
    /// Incident that caused this recovery.
    pub incident: AudioFaultIncident,
    /// Runtime-relative monotonic completion timestamp.
    pub recovered_at_ns: u64,
    /// Saturating time between detection and completed replacement.
    pub gap_ns: u64,
    /// Exact configuration that was activated.
    pub recovered: AudioNegotiationReport,
    /// Whether changed facts were admitted by an incident-bound approval.
    pub operator_approved_change: bool,
    /// Whether transport was resumed after the transaction.
    pub transport_resumed: bool,
    /// Whether the transport tick and session revision were both unchanged.
    ///
    /// This deliberately narrow fact does not claim that every live-state
    /// family has a serialized digest. The live owner separately preserves
    /// recorder, launcher, mixer, synth, and plugin objects in place while it
    /// replaces only the physical streams.
    pub transport_and_session_revision_preserved: bool,
    /// Tick before recovery stopped transport.
    pub transport_tick_before: i64,
    /// Tick after replacement and before any resumed callback advances it.
    pub transport_tick_after: i64,
    /// Session revision before replacement.
    pub session_revision_before: u64,
    /// Session revision after replacement.
    pub session_revision_after: u64,
    /// Gap-era commands observed and discarded before this report's evidence
    /// horizon. A command reserved before the replacement cutoff but inserted
    /// after that horizon remains safely filtered on a later callback and is
    /// intentionally outside this immutable count.
    pub stale_commands_discarded_before_report: usize,
    /// Gap-era input events observed and discarded before this report's
    /// evidence horizon. An event received before the cutoff but delayed past
    /// that horizon remains safely filtered on a later callback and is
    /// intentionally outside this immutable count.
    pub stale_input_events_discarded_before_report: usize,
    /// Whether every note-silencing path was armed.
    pub notes_silenced: bool,
}

/// Recovery protocol misuse or an unsafe candidate.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum AudioRecoveryError {
    /// No fault is active.
    #[error("no audio fault is awaiting recovery")]
    NoActiveIncident,
    /// An exact reopen was requested while the device is absent.
    #[error("the exact audio device is still absent")]
    DeviceAbsent,
    /// The retained exact configuration changed.
    #[error("the exact audio configuration changed: {diagnostic}")]
    ConfigurationChanged {
        /// Existing field-specific revalidation diagnostic.
        diagnostic: String,
    },
    /// A changed candidate has no explicit approval.
    #[error("changed audio recovery candidate requires explicit operator approval")]
    ApprovalRequired,
    /// Approval belongs to a different incident or plan.
    #[error("audio recovery approval does not match this incident and candidate")]
    ApprovalMismatch,
    /// Candidate validation failed against the supplied catalog.
    #[error("audio recovery candidate is unavailable: {0}")]
    CandidateUnavailable(String),
    /// The live owner cannot preserve rate-sensitive state across this
    /// candidate. Device identity may change after approval, but stream shape
    /// must remain exact for in-place recovery.
    #[error("approved audio recovery changes processing configuration: {detail}")]
    ProcessingConfigurationChanged {
        /// First incompatible processing fact.
        detail: String,
    },
    /// A completion permit belongs to an older incident.
    #[error("audio recovery permit is stale")]
    StalePermit,
}

/// Require identical processing facts while permitting device identities to
/// differ under explicit approval.
///
/// This is the safe in-place fallback boundary used by the live runtime. A
/// sample-rate, buffer, format, channel, role, input-presence, or clock-policy
/// change requires rebuilding rate-sensitive synth, plugin, mixer, and
/// recording state as a new runtime instead of disguising that reset as fault
/// recovery.
pub fn ensure_recovery_processing_compatible(
    previous: &AudioOpenPlan,
    candidate: &AudioOpenPlan,
) -> Result<(), AudioRecoveryError> {
    ensure_endpoint_processing_compatible("output", &previous.output, &candidate.output)?;
    match (&previous.input, &candidate.input) {
        (Some(previous), Some(candidate)) => {
            ensure_endpoint_processing_compatible("input", previous, candidate)?;
        }
        (None, None) => {}
        _ => {
            return Err(AudioRecoveryError::ProcessingConfigurationChanged {
                detail: "input presence changed".to_owned(),
            });
        }
    }
    if previous.requested.clock.value != candidate.requested.clock.value {
        return Err(AudioRecoveryError::ProcessingConfigurationChanged {
            detail: "duplex clock policy changed".to_owned(),
        });
    }
    Ok(())
}

fn ensure_endpoint_processing_compatible(
    direction: &str,
    previous: &PreparedAudioEndpoint,
    candidate: &PreparedAudioEndpoint,
) -> Result<(), AudioRecoveryError> {
    macro_rules! same {
        ($field:ident) => {
            if previous.$field != candidate.$field {
                return Err(AudioRecoveryError::ProcessingConfigurationChanged {
                    detail: format!("{direction}.{} changed", stringify!($field)),
                });
            }
        };
    }
    same!(direction);
    same!(sample_rate_hz);
    same!(buffer_frames);
    same!(sample_format);
    same!(channels);
    same!(roles);
    Ok(())
}

/// Pure control-side owner for one active audio plan and its fault history.
#[derive(Clone, Debug)]
pub struct AudioRecoveryCoordinator {
    active_plan: AudioOpenPlan,
    next_incident_id: u64,
    active_incident: Option<AudioFaultIncident>,
    last_report: Option<AudioRecoveryReport>,
}

impl AudioRecoveryCoordinator {
    /// Track recovery for an already activated immutable plan.
    #[must_use]
    pub fn new(active_plan: AudioOpenPlan) -> Self {
        Self {
            active_plan,
            next_incident_id: 1,
            active_incident: None,
            last_report: None,
        }
    }

    /// Open one incident. Repeated fault observations retain the first cause
    /// and timestamp so polling cannot split one gap into several reports.
    pub fn begin_fault(
        &mut self,
        kind: AudioFaultKind,
        detected_at_ns: u64,
        transport_was_playing: bool,
    ) -> &AudioFaultIncident {
        if self.active_incident.is_none() {
            let id = self.next_incident_id;
            self.next_incident_id = self.next_incident_id.saturating_add(1);
            self.active_incident = Some(AudioFaultIncident {
                id,
                kind,
                detected_at_ns,
                transport_was_playing,
                expected: self.active_plan.report(),
            });
        }
        self.active_incident
            .as_ref()
            .expect("fault incident was initialized")
    }

    /// Currently active incident, if recovery is required.
    #[must_use]
    pub fn active_incident(&self) -> Option<&AudioFaultIncident> {
        self.active_incident.as_ref()
    }

    /// Sole authoritative active plan.
    #[must_use]
    pub fn active_plan(&self) -> &AudioOpenPlan {
        &self.active_plan
    }

    /// Requested, negotiated, and fallback evidence derived from the active
    /// plan instead of retained as a second mutable truth.
    #[must_use]
    pub fn active_report(&self) -> AudioNegotiationReport {
        self.active_plan.report()
    }

    /// Last completed recovery report.
    #[must_use]
    pub fn last_report(&self) -> Option<&AudioRecoveryReport> {
        self.last_report.as_ref()
    }

    /// Compare the retained exact plan with one factual catalog snapshot.
    #[must_use]
    pub fn probe(&self, catalog: &AudioDeviceCatalog) -> AudioRecoveryProbe {
        probe_exact_plan(&self.active_plan, catalog)
    }

    /// Probe and authorize the retained plan against the current catalog.
    ///
    /// Readiness is derived inside this call so a caller cannot forge or reuse
    /// a stale public probe as authorization evidence.
    pub fn authorize_exact(
        &self,
        catalog: &AudioDeviceCatalog,
    ) -> Result<AudioRecoveryPermit, AudioRecoveryError> {
        let incident = self
            .active_incident
            .as_ref()
            .ok_or(AudioRecoveryError::NoActiveIncident)?;
        match self.probe(catalog) {
            AudioRecoveryProbe::ExactReopenReady => Ok(AudioRecoveryPermit {
                incident_id: incident.id,
                candidate: self.active_plan.clone(),
                operator_approved_change: false,
            }),
            AudioRecoveryProbe::DeviceAbsent { .. } => Err(AudioRecoveryError::DeviceAbsent),
            AudioRecoveryProbe::ConfigurationChanged { diagnostic } => {
                Err(AudioRecoveryError::ConfigurationChanged { diagnostic })
            }
        }
    }

    /// Authorize a changed complete plan for the existing control-side opener.
    ///
    /// The candidate is validated against the caller's catalog and requires
    /// an approval bound to this incident and this exact plan.
    pub fn authorize_changed(
        &self,
        candidate: &AudioOpenPlan,
        catalog: &AudioDeviceCatalog,
        approval: Option<&AudioRecoveryApproval>,
    ) -> Result<AudioRecoveryPermit, AudioRecoveryError> {
        let incident = self
            .active_incident
            .as_ref()
            .ok_or(AudioRecoveryError::NoActiveIncident)?;
        if candidate == &self.active_plan {
            return Err(AudioRecoveryError::ApprovalRequired);
        }
        candidate
            .revalidate(catalog)
            .map_err(|error| AudioRecoveryError::CandidateUnavailable(error.to_string()))?;
        let approval = approval.ok_or(AudioRecoveryError::ApprovalRequired)?;
        if approval.incident_id != incident.id || approval.candidate != *candidate {
            return Err(AudioRecoveryError::ApprovalMismatch);
        }
        Ok(AudioRecoveryPermit {
            incident_id: incident.id,
            candidate: candidate.clone(),
            operator_approved_change: true,
        })
    }

    /// Complete the active incident after physical stream start succeeds.
    pub fn complete(
        &mut self,
        permit: AudioRecoveryPermit,
        completion: AudioRecoveryCompletion,
    ) -> Result<&AudioRecoveryReport, AudioRecoveryError> {
        let incident = self
            .active_incident
            .take()
            .ok_or(AudioRecoveryError::NoActiveIncident)?;
        if permit.incident_id != incident.id {
            self.active_incident = Some(incident);
            return Err(AudioRecoveryError::StalePermit);
        }
        let transport_and_session_revision_preserved = completion.transport_tick_before
            == completion.transport_tick_after
            && completion.session_revision_before == completion.session_revision_after;
        let report = AudioRecoveryReport {
            gap_ns: completion
                .recovered_at_ns
                .saturating_sub(incident.detected_at_ns),
            incident,
            recovered_at_ns: completion.recovered_at_ns,
            recovered: permit.candidate.report(),
            operator_approved_change: permit.operator_approved_change,
            transport_resumed: completion.transport_resumed,
            transport_and_session_revision_preserved,
            transport_tick_before: completion.transport_tick_before,
            transport_tick_after: completion.transport_tick_after,
            session_revision_before: completion.session_revision_before,
            session_revision_after: completion.session_revision_after,
            stale_commands_discarded_before_report: completion
                .stale_commands_discarded_before_report,
            stale_input_events_discarded_before_report: completion
                .stale_input_events_discarded_before_report,
            notes_silenced: completion.notes_silenced,
        };
        self.active_plan = permit.candidate;
        self.last_report = Some(report);
        Ok(self
            .last_report
            .as_ref()
            .expect("completed recovery report was stored"))
    }
}

/// Classify exact device disappearance separately from configuration drift.
#[must_use]
pub fn probe_exact_plan(plan: &AudioOpenPlan, catalog: &AudioDeviceCatalog) -> AudioRecoveryProbe {
    let mut missing = Vec::new();
    collect_missing_endpoint(&plan.output, catalog, &mut missing);
    if let Some(input) = &plan.input {
        collect_missing_endpoint(input, catalog, &mut missing);
    }
    if !missing.is_empty() {
        let affected_backends: std::collections::BTreeSet<_> = missing
            .iter()
            .map(|endpoint| endpoint.backend.as_str())
            .collect();
        let expected_ids: std::collections::BTreeSet<_> = missing
            .iter()
            .map(|endpoint| {
                (
                    endpoint.backend.as_str(),
                    endpoint.backend_device_id.as_str(),
                )
            })
            .collect();
        let available_replacements = catalog
            .devices
            .iter()
            .filter(|device| {
                device.availability == AudioAvailability::Available
                    && device.identity_stability
                        == AudioIdentityStability::BackendReportedPersistent
                    && device.backend_device_id.as_deref().is_some_and(|id| {
                        affected_backends.contains(device.backend.as_str())
                            && !expected_ids.contains(&(device.backend.as_str(), id))
                    })
            })
            .count();
        return AudioRecoveryProbe::DeviceAbsent {
            endpoints: missing,
            available_replacements,
        };
    }
    match plan.revalidate(catalog) {
        Ok(()) => AudioRecoveryProbe::ExactReopenReady,
        Err(error) => AudioRecoveryProbe::ConfigurationChanged {
            diagnostic: error.to_string(),
        },
    }
}

fn collect_missing_endpoint(
    endpoint: &PreparedAudioEndpoint,
    catalog: &AudioDeviceCatalog,
    missing: &mut Vec<MissingAudioEndpoint>,
) {
    let available = catalog.devices.iter().any(|device| {
        device.backend == endpoint.device.backend
            && device.backend_device_id.as_deref()
                == Some(endpoint.device.backend_device_id.as_str())
            && device.availability == AudioAvailability::Available
            && device.identity_stability == AudioIdentityStability::BackendReportedPersistent
            && direction_matches(device.direction, endpoint.direction)
    });
    if !available {
        missing.push(MissingAudioEndpoint {
            direction: endpoint.direction,
            backend: endpoint.device.backend.clone(),
            backend_device_id: endpoint.device.backend_device_id.clone(),
        });
    }
}

fn direction_matches(actual: AudioDirection, required: AudioDirection) -> bool {
    actual == required || actual == AudioDirection::Duplex
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        AUDIO_DEVICE_CATALOG_SCHEMA_VERSION, AudioBufferRange, AudioDefaultStatus,
        AudioDeviceDescriptor, AudioDeviceFallback, AudioDeviceIdentity, AudioFallbackPolicy,
        AudioFieldSource, AudioInputFallback, AudioSampleFormat, AudioSupportedConfig,
        BufferSizeFallback, ChannelFallback, ResolvedAudioField, ResolvedAudioRequest,
        ResolvedAudioStreamRequest, SampleFormatFallback, SampleRateFallback,
    };

    fn field<T>(value: T, name: &str) -> ResolvedAudioField<T> {
        ResolvedAudioField {
            value,
            source: AudioFieldSource::Profile {
                profile: "studio".to_owned(),
                field: name.to_owned(),
            },
        }
    }

    fn endpoint(id: &str, sample_rate_hz: u32) -> PreparedAudioEndpoint {
        PreparedAudioEndpoint {
            direction: AudioDirection::Output,
            device: AudioDeviceIdentity {
                backend: "test".to_owned(),
                backend_device_id: id.to_owned(),
            },
            sample_rate_hz,
            buffer_frames: Some(256),
            sample_format: AudioSampleFormat::F32,
            channels: 2,
            roles: Vec::new(),
        }
    }

    fn plan(id: &str, sample_rate_hz: u32) -> AudioOpenPlan {
        let output = endpoint(id, sample_rate_hz);
        AudioOpenPlan {
            requested: ResolvedAudioRequest {
                output: ResolvedAudioStreamRequest {
                    device: field(output.device.clone(), "output.device"),
                    sample_rate_hz: field(sample_rate_hz, "output.sample_rate_hz"),
                    buffer_frames: field(256, "output.buffer_frames"),
                    sample_format: field(AudioSampleFormat::F32, "output.sample_format"),
                    channels: field(2, "output.channels"),
                    minimum_channels: field(2, "source.minimum_output_channels"),
                    roles: field(Vec::new(), "output.roles"),
                },
                input: None,
                clock: field(None, "clock"),
                fallback: field(
                    AudioFallbackPolicy {
                        device: AudioDeviceFallback::Reject,
                        sample_rate: SampleRateFallback::Reject,
                        buffer_size: BufferSizeFallback::Reject,
                        sample_format: SampleFormatFallback::Reject,
                        channels: ChannelFallback::Reject,
                        input: AudioInputFallback::Reject,
                    },
                    "fallback",
                ),
            },
            output,
            input: None,
            fallbacks: Vec::new(),
        }
    }

    fn descriptor(id: &str, sample_rate_hz: u32) -> AudioDeviceDescriptor {
        AudioDeviceDescriptor {
            catalog_id: format!("test:{id}"),
            backend_device_id: Some(id.to_owned()),
            identity_stability: AudioIdentityStability::BackendReportedPersistent,
            backend: "test".to_owned(),
            direction: AudioDirection::Output,
            display_name: id.to_owned(),
            availability: AudioAvailability::Available,
            default_input: AudioDefaultStatus::NotDefault,
            default_output: AudioDefaultStatus::NotDefault,
            configurations: vec![AudioSupportedConfig {
                direction: AudioDirection::Output,
                channels: 2,
                sample_format: "f32".to_owned(),
                min_sample_rate_hz: sample_rate_hz,
                max_sample_rate_hz: sample_rate_hz,
                buffer_range: AudioBufferRange::Range {
                    min_frames: 256,
                    max_frames: 256,
                },
            }],
        }
    }

    fn catalog(devices: Vec<AudioDeviceDescriptor>) -> AudioDeviceCatalog {
        AudioDeviceCatalog {
            schema_version: AUDIO_DEVICE_CATALOG_SCHEMA_VERSION,
            devices,
            issues: Vec::new(),
        }
    }

    #[test]
    fn disappearance_never_selects_an_available_replacement() {
        let plan = plan("main", 48_000);
        let other = descriptor("other", 48_000);
        assert_eq!(
            probe_exact_plan(&plan, &catalog(vec![other])),
            AudioRecoveryProbe::DeviceAbsent {
                endpoints: vec![MissingAudioEndpoint {
                    direction: AudioDirection::Output,
                    backend: "test".to_owned(),
                    backend_device_id: "main".to_owned(),
                }],
                available_replacements: 1,
            }
        );
    }

    #[test]
    fn exact_reappearance_is_ready_but_changed_configuration_is_not() {
        let plan = plan("main", 48_000);
        assert_eq!(
            probe_exact_plan(&plan, &catalog(vec![descriptor("main", 48_000)])),
            AudioRecoveryProbe::ExactReopenReady
        );
        assert!(matches!(
            probe_exact_plan(&plan, &catalog(vec![descriptor("main", 44_100)])),
            AudioRecoveryProbe::ConfigurationChanged { .. }
        ));
    }

    #[test]
    fn exact_reconnect_needs_no_approval_but_fallback_does() {
        let original = plan("main", 48_000);
        let replacement = plan("other", 48_000);
        let all = catalog(vec![
            descriptor("main", 48_000),
            descriptor("other", 48_000),
        ]);
        let mut recovery = AudioRecoveryCoordinator::new(original.clone());
        let incident = recovery
            .begin_fault(AudioFaultKind::OutputStreamFailed, 10, true)
            .clone();

        assert!(recovery.authorize_exact(&all).is_ok());
        assert_eq!(
            recovery.authorize_changed(&replacement, &all, None),
            Err(AudioRecoveryError::ApprovalRequired)
        );
        let approval = AudioRecoveryApproval::for_candidate(&incident, &replacement);
        let permit = recovery
            .authorize_changed(&replacement, &all, Some(&approval))
            .unwrap();
        let report = recovery
            .complete(
                permit,
                AudioRecoveryCompletion {
                    recovered_at_ns: 20,
                    transport_tick_before: 480,
                    transport_tick_after: 480,
                    session_revision_before: 2,
                    session_revision_after: 2,
                    notes_silenced: true,
                    transport_resumed: true,
                    ..AudioRecoveryCompletion::default()
                },
            )
            .unwrap();
        assert!(report.operator_approved_change);
        assert_eq!(report.recovered, replacement.report());
        assert!(report.transport_and_session_revision_preserved);
        assert_eq!(recovery.active_plan(), &replacement);
        assert_eq!(recovery.active_report(), replacement.report());
    }

    #[test]
    fn approved_device_fallback_keeps_processing_shape_but_rate_change_is_rejected() {
        let original = plan("main", 48_000);
        let fallback = plan("other", 48_000);
        let changed_rate = plan("other", 44_100);
        ensure_recovery_processing_compatible(&original, &fallback).unwrap();
        assert!(matches!(
            ensure_recovery_processing_compatible(&original, &changed_rate),
            Err(AudioRecoveryError::ProcessingConfigurationChanged { ref detail })
                if detail == "output.sample_rate_hz changed"
        ));
    }

    #[test]
    fn approval_cannot_cross_an_incident_or_candidate() {
        let original = plan("main", 48_000);
        let replacement = plan("other", 48_000);
        let third = plan("third", 48_000);
        let all = catalog(vec![
            descriptor("main", 48_000),
            descriptor("other", 48_000),
            descriptor("third", 48_000),
        ]);
        let mut recovery = AudioRecoveryCoordinator::new(original);
        let incident = recovery
            .begin_fault(AudioFaultKind::OutputStreamFailed, 10, false)
            .clone();
        let approval = AudioRecoveryApproval::for_candidate(&incident, &replacement);
        assert_eq!(
            recovery.authorize_changed(&third, &all, Some(&approval)),
            Err(AudioRecoveryError::ApprovalMismatch)
        );
    }

    #[test]
    fn completion_reports_gap_configuration_stale_inputs_and_preserved_state() {
        let original = plan("main", 48_000);
        let all = catalog(vec![descriptor("main", 48_000)]);
        let mut recovery = AudioRecoveryCoordinator::new(original.clone());
        recovery.begin_fault(AudioFaultKind::DeviceDisappeared, 100, true);
        let permit = recovery.authorize_exact(&all).unwrap();
        let report = recovery
            .complete(
                permit,
                AudioRecoveryCompletion {
                    recovered_at_ns: 350,
                    transport_tick_before: 960,
                    transport_tick_after: 960,
                    session_revision_before: 7,
                    session_revision_after: 7,
                    stale_commands_discarded_before_report: 2,
                    stale_input_events_discarded_before_report: 3,
                    notes_silenced: true,
                    transport_resumed: true,
                },
            )
            .unwrap();
        assert_eq!(report.gap_ns, 250);
        assert_eq!(report.recovered, original.report());
        assert!(report.transport_and_session_revision_preserved);
        assert!(report.notes_silenced);
        assert_eq!(report.stale_commands_discarded_before_report, 2);
        assert_eq!(report.stale_input_events_discarded_before_report, 3);
        assert!(report.transport_resumed);
        let json = serde_json::to_string(report).unwrap();
        assert_eq!(
            serde_json::from_str::<AudioRecoveryReport>(&json).unwrap(),
            report.clone()
        );
    }

    #[test]
    fn changed_runtime_state_is_visible_in_the_report() {
        let original = plan("main", 48_000);
        let all = catalog(vec![descriptor("main", 48_000)]);
        let mut recovery = AudioRecoveryCoordinator::new(original.clone());
        recovery.begin_fault(AudioFaultKind::OutputStreamFailed, 0, false);
        let permit = recovery.authorize_exact(&all).unwrap();
        let report = recovery
            .complete(
                permit,
                AudioRecoveryCompletion {
                    recovered_at_ns: 1,
                    transport_tick_before: 1,
                    transport_tick_after: 2,
                    session_revision_before: 3,
                    session_revision_after: 4,
                    ..AudioRecoveryCompletion::default()
                },
            )
            .unwrap();
        assert!(!report.transport_and_session_revision_preserved);
    }
}
