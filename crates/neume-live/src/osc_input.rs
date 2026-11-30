//! Bounded OSC control input over the owner-backed endpoint namespace.
//!
//! UDP authorization, parsing, source rate limiting, and the first bounded
//! queue belong to [`neume_rt::OscInput`]. This module consumes those decoded
//! messages on a control worker, validates them against the current immutable
//! [`EndpointNamespace`] in one shared endpoint publication, translates bundle
//! timetags through the runtime's existing [`neume_rt::PulseClock`], and
//! lowers due writes through [`write_endpoint_in_namespace`]. The audio
//! callback sees only the existing fixed-capacity runtime command queue.

use std::net::SocketAddr;
use std::str::FromStr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use neume_bus::{
    EndpointDescriptor, EndpointNamespace, EndpointPath, EndpointValue, EndpointValueKind,
    EndpointWriteError,
};
use neume_rt::{
    OscIngressMessage, OscInput, OscInputConfig, OscInputMonitor, OscInputOpenError,
    OscInputReceiveError, OscInputSnapshot, PulseFrame, PulseSource,
};
use thiserror::Error;

use crate::endpoint_publication::EndpointPublication;
use crate::{EndpointAdapterError, LiveRuntime, write_endpoint_in_namespace};

const NTP_UNIX_EPOCH_OFFSET_SECONDS: u64 = 2_208_988_800;
const OSC_IMMEDIATE_SECONDS: u32 = 0;
const OSC_IMMEDIATE_FRACTIONAL: u32 = 1;
const MAX_PENDING_WRITES: usize = 65_536;
const MIN_WORKER_POLL: Duration = Duration::from_millis(1);
const MAX_WORKER_POLL: Duration = Duration::from_millis(100);

/// Fixed configuration for one OSC-to-endpoint control worker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OscControlInputConfig {
    /// Bounded network receive configuration owned by `neume-rt`.
    pub network: OscInputConfig,
    /// Maximum future-timetag writes retained by the control worker.
    pub max_pending_writes: usize,
    /// Longest interval between due-write checks.
    pub worker_poll_interval: Duration,
}

impl Default for OscControlInputConfig {
    fn default() -> Self {
        Self {
            network: OscInputConfig::default(),
            max_pending_writes: 256,
            worker_poll_interval: Duration::from_millis(2),
        }
    }
}

/// Failure to construct a bounded OSC control worker.
#[derive(Debug, Error)]
pub enum OscControlInputError {
    /// One local fixed bound was invalid.
    #[error("invalid OSC control input configuration: {0}")]
    InvalidConfiguration(&'static str),
    /// The network receive edge could not be opened.
    #[error(transparent)]
    Network(#[from] OscInputOpenError),
    /// The validation and lowering worker could not be spawned.
    #[error("could not spawn OSC endpoint-admission worker")]
    Spawn,
}

/// Monotonic control-worker counters plus the underlying network snapshot.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OscControlInputSnapshot {
    /// UDP/decode/rate-limit evidence from `neume-rt`.
    pub network: OscInputSnapshot,
    /// Messages whose address was not a canonical endpoint path.
    pub invalid_addresses: u64,
    /// Canonical paths absent from the supplied owner-backed projection.
    pub unknown_endpoints: u64,
    /// Messages whose OSC argument tags did not match endpoint metadata.
    pub type_rejections: u64,
    /// Writes rejected because their endpoint was read-only.
    pub read_only_rejections: u64,
    /// Values rejected by owner-provided finite range, step, or enum laws.
    pub value_rejections: u64,
    /// Bundle timetags that could not be translated safely.
    pub timetag_rejections: u64,
    /// Writes accepted for a future OSC timetag.
    pub scheduled_writes: u64,
    /// Future writes rejected because the fixed pending store was full.
    pub pending_overflow_writes: u64,
    /// Validated writes accepted by the existing runtime command queue.
    pub applied_writes: u64,
    /// Validated writes rejected by the existing saturated runtime queue.
    pub runtime_saturated_writes: u64,
    /// Writes whose owner disappeared or otherwise failed during lowering.
    pub lowering_rejections: u64,
    /// Current number of future writes retained by the worker.
    pub pending_writes: usize,
    /// Musical beat translated from the most recent accepted bundle timetag.
    pub last_translated_target_beat: Option<f64>,
}

#[derive(Default)]
struct OscControlMetrics {
    invalid_addresses: AtomicU64,
    unknown_endpoints: AtomicU64,
    type_rejections: AtomicU64,
    read_only_rejections: AtomicU64,
    value_rejections: AtomicU64,
    timetag_rejections: AtomicU64,
    scheduled_writes: AtomicU64,
    pending_overflow_writes: AtomicU64,
    applied_writes: AtomicU64,
    runtime_saturated_writes: AtomicU64,
    lowering_rejections: AtomicU64,
    pending_writes: AtomicUsize,
    last_translated_target_beat_bits: AtomicU64,
    has_translated_target_beat: AtomicBool,
}

impl OscControlMetrics {
    fn snapshot(&self, network: OscInputSnapshot) -> OscControlInputSnapshot {
        let has_target = self.has_translated_target_beat.load(Ordering::Acquire);
        OscControlInputSnapshot {
            network,
            invalid_addresses: self.invalid_addresses.load(Ordering::Relaxed),
            unknown_endpoints: self.unknown_endpoints.load(Ordering::Relaxed),
            type_rejections: self.type_rejections.load(Ordering::Relaxed),
            read_only_rejections: self.read_only_rejections.load(Ordering::Relaxed),
            value_rejections: self.value_rejections.load(Ordering::Relaxed),
            timetag_rejections: self.timetag_rejections.load(Ordering::Relaxed),
            scheduled_writes: self.scheduled_writes.load(Ordering::Relaxed),
            pending_overflow_writes: self.pending_overflow_writes.load(Ordering::Relaxed),
            applied_writes: self.applied_writes.load(Ordering::Relaxed),
            runtime_saturated_writes: self.runtime_saturated_writes.load(Ordering::Relaxed),
            lowering_rejections: self.lowering_rejections.load(Ordering::Relaxed),
            pending_writes: self.pending_writes.load(Ordering::Relaxed),
            last_translated_target_beat: has_target.then(|| {
                f64::from_bits(
                    self.last_translated_target_beat_bits
                        .load(Ordering::Acquire),
                )
            }),
        }
    }

    fn record_target_beat(&self, beat: f64) {
        self.last_translated_target_beat_bits
            .store(beat.to_bits(), Ordering::Release);
        self.has_translated_target_beat
            .store(true, Ordering::Release);
    }
}

/// Running OSC control-input edge.
///
/// The shared publication is the exact projection exposed to remote
/// controllers and discovery adapters. Publishing a newer revision changes
/// admission without rebuilding this worker.
pub struct OscControlInput {
    local: SocketAddr,
    network_monitor: OscInputMonitor,
    metrics: Arc<OscControlMetrics>,
    shutdown: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl OscControlInput {
    /// Bind the network worker and start endpoint validation/lowering.
    ///
    /// `runtime` is shared only with this control worker. Its existing
    /// fixed-capacity command queue remains the sole callback admission path.
    ///
    /// # Errors
    ///
    /// Returns [`OscControlInputError`] for invalid local limits, network
    /// authorization/socket failures, or worker spawn failure.
    pub fn bind(
        runtime: Arc<LiveRuntime>,
        publication: Arc<EndpointPublication>,
        config: OscControlInputConfig,
    ) -> Result<Self, OscControlInputError> {
        validate_control_config(&config)?;
        let input = OscInput::open(config.network)?;
        let local = input.local_addr();
        let network_monitor = input.monitor();
        let pulse = runtime.pulse_clock();
        let metrics = Arc::new(OscControlMetrics::default());
        let worker_metrics = Arc::clone(&metrics);
        let shutdown = Arc::new(AtomicBool::new(false));
        let worker_shutdown = Arc::clone(&shutdown);
        let max_pending = config.max_pending_writes;
        let poll = config.worker_poll_interval;
        let join = std::thread::Builder::new()
            .name("neume-osc-control".to_owned())
            .spawn(move || {
                let mut pending = Vec::with_capacity(max_pending);
                while !worker_shutdown.load(Ordering::Acquire) {
                    dispatch_due(
                        &runtime,
                        &publication,
                        &worker_metrics,
                        &mut pending,
                        Instant::now(),
                    );
                    let timeout = next_receive_timeout(&pending, poll, Instant::now());
                    match input.recv_timeout(timeout) {
                        Ok(message) => admit_message(
                            &runtime,
                            &publication,
                            pulse.as_ref(),
                            &worker_metrics,
                            &mut pending,
                            max_pending,
                            &message,
                        ),
                        Err(OscInputReceiveError::Timeout) => {}
                        Err(OscInputReceiveError::Disconnected) => break,
                    }
                }
            })
            .map_err(|_| OscControlInputError::Spawn)?;
        Ok(Self {
            local,
            network_monitor,
            metrics,
            shutdown,
            join: Some(join),
        })
    }

    /// Local UDP socket address selected by the network edge.
    #[must_use]
    pub const fn local_addr(&self) -> SocketAddr {
        self.local
    }

    /// Sample network and endpoint-admission evidence.
    #[must_use]
    pub fn snapshot(&self) -> OscControlInputSnapshot {
        self.metrics.snapshot(self.network_monitor.snapshot())
    }
}

impl Drop for OscControlInput {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Release);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

fn validate_control_config(config: &OscControlInputConfig) -> Result<(), OscControlInputError> {
    if config.max_pending_writes == 0 || config.max_pending_writes > MAX_PENDING_WRITES {
        return Err(OscControlInputError::InvalidConfiguration(
            "pending-write capacity must be in 1..=65536",
        ));
    }
    if config.worker_poll_interval < MIN_WORKER_POLL
        || config.worker_poll_interval > MAX_WORKER_POLL
    {
        return Err(OscControlInputError::InvalidConfiguration(
            "worker poll interval must be between 1 and 100 milliseconds",
        ));
    }
    Ok(())
}

struct ScheduledEndpointWrite {
    due: Instant,
    path: EndpointPath,
    value: EndpointValue,
}

fn next_receive_timeout(
    pending: &[ScheduledEndpointWrite],
    poll: Duration,
    now: Instant,
) -> Duration {
    pending.first().map_or(poll, |next| {
        next.due.saturating_duration_since(now).min(poll)
    })
}

fn admit_message(
    runtime: &LiveRuntime,
    publication: &EndpointPublication,
    pulse: &dyn PulseSource,
    metrics: &OscControlMetrics,
    pending: &mut Vec<ScheduledEndpointWrite>,
    max_pending: usize,
    ingress: &OscIngressMessage,
) {
    let revision = publication.snapshot();
    let admission = match resolve_endpoint_write(revision.namespace(), ingress) {
        Ok(admission) => admission,
        Err(IngressRejection::InvalidAddress) => {
            metrics.invalid_addresses.fetch_add(1, Ordering::Relaxed);
            return;
        }
        Err(IngressRejection::UnknownEndpoint) => {
            metrics.unknown_endpoints.fetch_add(1, Ordering::Relaxed);
            return;
        }
        Err(IngressRejection::Value(ValueRejection::Type)) => {
            metrics.type_rejections.fetch_add(1, Ordering::Relaxed);
            return;
        }
        Err(IngressRejection::Value(ValueRejection::ReadOnly)) => {
            metrics.read_only_rejections.fetch_add(1, Ordering::Relaxed);
            return;
        }
        Err(IngressRejection::Value(ValueRejection::Value)) => {
            metrics.value_rejections.fetch_add(1, Ordering::Relaxed);
            return;
        }
    };
    let now_system = SystemTime::now();
    let now_instant = Instant::now();
    let Ok(dispatch) = translate_timetag(ingress.timetag, now_system, now_instant, pulse.sample())
    else {
        metrics.timetag_rejections.fetch_add(1, Ordering::Relaxed);
        return;
    };
    if dispatch.was_translated {
        metrics.record_target_beat(dispatch.target_beat);
    }
    let write = ScheduledEndpointWrite {
        due: dispatch.due,
        path: admission.path,
        value: admission.value,
    };
    if write.due <= now_instant {
        apply_write(runtime, publication, metrics, &write);
        return;
    }
    if pending.len() >= max_pending {
        metrics
            .pending_overflow_writes
            .fetch_add(1, Ordering::Relaxed);
        return;
    }
    let inserted = enqueue_pending(pending, max_pending, write);
    debug_assert!(
        inserted,
        "capacity was checked immediately before insertion"
    );
    metrics.scheduled_writes.fetch_add(1, Ordering::Relaxed);
    metrics
        .pending_writes
        .store(pending.len(), Ordering::Release);
}

fn enqueue_pending(
    pending: &mut Vec<ScheduledEndpointWrite>,
    max_pending: usize,
    write: ScheduledEndpointWrite,
) -> bool {
    if pending.len() >= max_pending {
        return false;
    }
    let position = pending.partition_point(|existing| existing.due <= write.due);
    pending.insert(position, write);
    true
}

fn dispatch_due(
    runtime: &LiveRuntime,
    publication: &EndpointPublication,
    metrics: &OscControlMetrics,
    pending: &mut Vec<ScheduledEndpointWrite>,
    now: Instant,
) {
    while pending.first().is_some_and(|write| write.due <= now) {
        let write = pending.remove(0);
        apply_write(runtime, publication, metrics, &write);
    }
    metrics
        .pending_writes
        .store(pending.len(), Ordering::Release);
}

fn apply_write(
    runtime: &LiveRuntime,
    publication: &EndpointPublication,
    metrics: &OscControlMetrics,
    write: &ScheduledEndpointWrite,
) {
    let revision = publication.snapshot();
    match write_endpoint_in_namespace(runtime, revision.namespace(), &write.path, &write.value) {
        Ok(()) => {
            metrics.applied_writes.fetch_add(1, Ordering::Relaxed);
        }
        Err(EndpointAdapterError::RuntimeSaturated(_)) => {
            metrics
                .runtime_saturated_writes
                .fetch_add(1, Ordering::Relaxed);
        }
        Err(EndpointAdapterError::InvalidWrite(EndpointWriteError::ReadOnly)) => {
            metrics.read_only_rejections.fetch_add(1, Ordering::Relaxed);
        }
        Err(EndpointAdapterError::InvalidWrite(_)) => {
            metrics.value_rejections.fetch_add(1, Ordering::Relaxed);
        }
        Err(_) => {
            metrics.lowering_rejections.fetch_add(1, Ordering::Relaxed);
        }
    }
}

struct ResolvedEndpointWrite {
    path: EndpointPath,
    value: EndpointValue,
}

enum IngressRejection {
    InvalidAddress,
    UnknownEndpoint,
    Value(ValueRejection),
}

fn resolve_endpoint_write(
    namespace: &EndpointNamespace,
    ingress: &OscIngressMessage,
) -> Result<ResolvedEndpointWrite, IngressRejection> {
    let path = EndpointPath::from_str(&ingress.message.addr)
        .map_err(|_| IngressRejection::InvalidAddress)?;
    let descriptor = namespace
        .get(&path)
        .ok_or(IngressRejection::UnknownEndpoint)?;
    let value = endpoint_value_from_osc(descriptor, &ingress.message.args)
        .map_err(IngressRejection::Value)?;
    Ok(ResolvedEndpointWrite { path, value })
}

#[derive(Debug)]
enum ValueRejection {
    Type,
    ReadOnly,
    Value,
}

fn endpoint_value_from_osc(
    descriptor: &EndpointDescriptor,
    arguments: &[neume_rt::rosc::OscType],
) -> Result<EndpointValue, ValueRejection> {
    use neume_rt::rosc::OscType;

    if !descriptor.access().can_write() {
        return Err(ValueRejection::ReadOnly);
    }
    let value = match (descriptor.value_kind(), arguments) {
        (EndpointValueKind::Trigger, []) => EndpointValue::Trigger,
        (EndpointValueKind::Boolean, [OscType::Bool(value)]) => EndpointValue::Boolean(*value),
        (EndpointValueKind::Integer, [OscType::Int(value)]) => {
            EndpointValue::Integer(i64::from(*value))
        }
        (EndpointValueKind::Integer, [OscType::Long(value)]) => EndpointValue::Integer(*value),
        (EndpointValueKind::Float, [OscType::Float(value)]) => {
            EndpointValue::Float(f64::from(*value))
        }
        (EndpointValueKind::Float, [OscType::Double(value)]) => EndpointValue::Float(*value),
        (EndpointValueKind::Text, [OscType::String(value)]) => EndpointValue::Text(value.clone()),
        (EndpointValueKind::Enum { .. }, [OscType::String(value)]) => {
            EndpointValue::Enum(value.clone())
        }
        _ => return Err(ValueRejection::Type),
    };
    descriptor
        .validate_write(&value)
        .map_err(|error| match error {
            EndpointWriteError::ReadOnly => ValueRejection::ReadOnly,
            EndpointWriteError::WrongKind { .. } => ValueRejection::Type,
            EndpointWriteError::NonFinite
            | EndpointWriteError::OutOfRange { .. }
            | EndpointWriteError::OffStep { .. }
            | EndpointWriteError::UnknownChoice(_) => ValueRejection::Value,
        })?;
    Ok(value)
}

struct TranslatedDispatchTime {
    due: Instant,
    target_beat: f64,
    was_translated: bool,
}

fn translate_timetag(
    timetag: Option<neume_rt::rosc::OscTime>,
    now_system: SystemTime,
    now_instant: Instant,
    pulse: PulseFrame,
) -> Result<TranslatedDispatchTime, ()> {
    let Some(timetag) = timetag else {
        return Ok(TranslatedDispatchTime {
            due: now_instant,
            target_beat: pulse.beat,
            was_translated: false,
        });
    };
    if timetag.seconds == OSC_IMMEDIATE_SECONDS && timetag.fractional == OSC_IMMEDIATE_FRACTIONAL {
        return Ok(TranslatedDispatchTime {
            due: now_instant,
            target_beat: pulse.beat,
            was_translated: false,
        });
    }
    if u64::from(timetag.seconds) < NTP_UNIX_EPOCH_OFFSET_SECONDS
        || !pulse.bpm.is_finite()
        || pulse.bpm <= 0.0
        || !pulse.beat.is_finite()
    {
        return Err(());
    }
    let unix_seconds = u64::from(timetag.seconds) - NTP_UNIX_EPOCH_OFFSET_SECONDS;
    let nanos = ((u64::from(timetag.fractional) * 1_000_000_000) >> 32) as u32;
    let target_system = UNIX_EPOCH
        .checked_add(Duration::new(unix_seconds, nanos))
        .ok_or(())?;
    let delta = target_system.duration_since(now_system).unwrap_or_default();
    let due = now_instant.checked_add(delta).ok_or(())?;
    let target_beat = pulse.beat + delta.as_secs_f64() * pulse.bpm / 60.0;
    if !target_beat.is_finite() {
        return Err(());
    }
    Ok(TranslatedDispatchTime {
        due,
        target_beat,
        was_translated: true,
    })
}

#[cfg(test)]
mod tests {
    use neume_bus::{EndpointAccess, EndpointRange};

    use super::*;

    fn descriptor(kind: EndpointValueKind, access: EndpointAccess) -> EndpointDescriptor {
        EndpointDescriptor::new(
            EndpointPath::from_segments(["test"]).unwrap(),
            "Test",
            kind,
            access,
        )
        .unwrap()
    }

    #[test]
    fn exact_osc_types_are_checked_before_owner_write_validation() {
        let float = descriptor(EndpointValueKind::Float, EndpointAccess::ReadWrite)
            .with_range(EndpointRange::new(-1.0, 1.0, None).unwrap())
            .unwrap();
        assert_eq!(
            endpoint_value_from_osc(&float, &[neume_rt::rosc::OscType::Float(0.5)]).unwrap(),
            EndpointValue::Float(0.5)
        );
        assert!(matches!(
            endpoint_value_from_osc(&float, &[neume_rt::rosc::OscType::Int(1)]),
            Err(ValueRejection::Type)
        ));
        assert!(matches!(
            endpoint_value_from_osc(&float, &[neume_rt::rosc::OscType::Double(2.0)]),
            Err(ValueRejection::Value)
        ));
        assert!(matches!(
            endpoint_value_from_osc(
                &descriptor(EndpointValueKind::Float, EndpointAccess::ReadOnly),
                &[neume_rt::rosc::OscType::Float(0.5)],
            ),
            Err(ValueRejection::ReadOnly)
        ));
    }

    #[test]
    fn trigger_requires_zero_arguments_and_enum_uses_owner_choices() {
        let trigger = descriptor(EndpointValueKind::Trigger, EndpointAccess::WriteOnly);
        assert_eq!(
            endpoint_value_from_osc(&trigger, &[]).unwrap(),
            EndpointValue::Trigger
        );
        assert!(matches!(
            endpoint_value_from_osc(&trigger, &[neume_rt::rosc::OscType::Bool(true)]),
            Err(ValueRejection::Type)
        ));

        let enumeration = descriptor(
            EndpointValueKind::Enum {
                choices: vec!["internal".to_owned(), "link".to_owned()],
            },
            EndpointAccess::ReadWrite,
        );
        assert_eq!(
            endpoint_value_from_osc(
                &enumeration,
                &[neume_rt::rosc::OscType::String("link".to_owned())],
            )
            .unwrap(),
            EndpointValue::Enum("link".to_owned())
        );
        assert!(matches!(
            endpoint_value_from_osc(
                &enumeration,
                &[neume_rt::rosc::OscType::String("other".to_owned())],
            ),
            Err(ValueRejection::Value)
        ));
    }

    #[test]
    fn timetag_uses_existing_pulse_tempo_for_musical_translation() {
        let now_system = UNIX_EPOCH + Duration::from_secs(1_000_000);
        let now_instant = Instant::now();
        let target_system = now_system + Duration::from_millis(500);
        let timetag = neume_rt::rosc::OscTime::try_from(target_system).unwrap();
        let translated = translate_timetag(
            Some(timetag),
            now_system,
            now_instant,
            PulseFrame {
                bpm: 120.0,
                beat: 16.0,
                phase: 0.0,
                quantum: 4.0,
            },
        )
        .unwrap();
        assert_eq!(translated.due, now_instant + Duration::from_millis(500));
        assert!((translated.target_beat - 17.0).abs() < 1.0e-8);
        assert!(translated.was_translated);
    }

    #[test]
    fn pending_store_insertion_is_ordered_and_capped_without_growth() {
        let now = Instant::now();
        let mut pending: Vec<ScheduledEndpointWrite> = Vec::with_capacity(2);
        for offset in [20, 10] {
            let write = ScheduledEndpointWrite {
                due: now + Duration::from_millis(offset),
                path: EndpointPath::from_segments(["test"]).unwrap(),
                value: EndpointValue::Trigger,
            };
            assert!(enqueue_pending(&mut pending, 2, write));
        }
        assert_eq!(pending.capacity(), 2);
        assert_eq!(pending[0].due, now + Duration::from_millis(10));
        assert_eq!(pending[1].due, now + Duration::from_millis(20));
        assert!(!enqueue_pending(
            &mut pending,
            2,
            ScheduledEndpointWrite {
                due: now + Duration::from_millis(30),
                path: EndpointPath::from_segments(["test"]).unwrap(),
                value: EndpointValue::Trigger,
            },
        ));
        assert_eq!(pending.len(), 2);
        assert_eq!(pending.capacity(), 2);
    }

    #[test]
    fn invalid_control_limits_are_rejected_before_socket_open() {
        let result = validate_control_config(&OscControlInputConfig {
            max_pending_writes: 0,
            ..OscControlInputConfig::default()
        });
        assert!(matches!(
            result,
            Err(OscControlInputError::InvalidConfiguration(_))
        ));
    }
}
