//! Bounded Link Audio contracts for the separately licensed provider.
//!
//! Neume's audited provider-local `rusty_link` fork exposes Ableton's bundled
//! Link Audio C API and the underlying sink identity through safe ownership
//! types. This module wires that native surface into the same `AblLink` object
//! used for tempo and phase while retaining the deterministic simulator for
//! tests that must not depend on network peers.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use crossbeam_queue::ArrayQueue;
use neume_rt::{AsyncBridgeConfig, AsyncBridgeError, AsyncBridgeTuning};
use rusty_link::{AblLink, AudioSink, AudioSinkBuffer, AudioSource, SessionState};

/// `rusty_link` release audited by this provider.
pub const AUDITED_RUSTY_LINK_VERSION: &str = "0.4.9+neume-link-audio.1";

/// Provenance of the provider-local safe Link Audio fork.
pub const LINK_AUDIO_NATIVE_PROVENANCE: &str = "provider-local GPL fork of rusty_link 0.4.9 over Ableton's bundled abl_link and LinkAudioSink::id";

/// Maximum UTF-8 byte length accepted for a display name.
pub const MAX_LINK_AUDIO_NAME_BYTES: usize = 255;

/// Native capability status for the audited binding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkAudioNativeAvailability {
    /// Whether a production adapter can currently be constructed.
    pub available: bool,
    /// Exact audited Rust binding release.
    pub binding_version: &'static str,
    /// Precise reason when unavailable.
    pub reason: Option<&'static str>,
}

/// Return the honest native capability status.
#[must_use]
pub const fn native_link_audio_availability() -> LinkAudioNativeAvailability {
    LinkAudioNativeAvailability {
        available: true,
        binding_version: AUDITED_RUSTY_LINK_VERSION,
        reason: None,
    }
}

macro_rules! link_audio_id {
    ($name:ident, $description:literal) => {
        #[doc = $description]
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name([u8; 8]);

        impl $name {
            /// Construct an ID from the exact eight bytes supplied by Link Audio.
            #[must_use]
            pub const fn from_bytes(bytes: [u8; 8]) -> Self {
                Self(bytes)
            }

            /// Return the exact Link Audio identifier bytes.
            #[must_use]
            pub const fn bytes(self) -> [u8; 8] {
                self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                for byte in self.0 {
                    write!(formatter, "{byte:02x}")?;
                }
                Ok(())
            }
        }
    };
}

link_audio_id!(LinkAudioPeerId, "Persistent Link Audio peer identity.");
link_audio_id!(
    LinkAudioChannelId,
    "Persistent Link Audio channel identity."
);
link_audio_id!(
    LinkAudioSessionId,
    "Identity of the Link session that produced a buffer."
);

/// Validated mutable human-readable Link Audio name.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LinkAudioName(Box<str>);

impl LinkAudioName {
    /// Validate a display name before it reaches the native boundary.
    pub fn new(value: impl Into<String>) -> Result<Self, LinkAudioError> {
        let value = value.into();
        if value.is_empty() {
            return Err(LinkAudioError::InvalidName("name must not be empty"));
        }
        if value.len() > MAX_LINK_AUDIO_NAME_BYTES {
            return Err(LinkAudioError::InvalidName(
                "name exceeds the provider's 255-byte bound",
            ));
        }
        if value.as_bytes().contains(&0) {
            return Err(LinkAudioError::InvalidName(
                "name contains an interior NUL byte",
            ));
        }
        Ok(Self(value.into_boxed_str()))
    }

    /// Borrow the current display name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for LinkAudioName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Persistent peer identity paired with a mutable display name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkAudioPeer {
    /// Stable identity supplied by Link Audio.
    pub id: LinkAudioPeerId,
    /// Mutable human-readable name.
    pub name: LinkAudioName,
}

/// Persistent channel identity and its current display metadata.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkAudioChannel {
    /// Stable channel identity supplied by Link Audio.
    pub id: LinkAudioChannelId,
    /// Mutable channel name.
    pub name: LinkAudioName,
    /// Stable identity of the publishing peer.
    pub peer_id: LinkAudioPeerId,
    /// Mutable name of the publishing peer.
    pub peer_name: LinkAudioName,
}

/// Change observed while refreshing a channel catalog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelCatalogChange {
    /// A previously unknown persistent ID appeared.
    Discovered,
    /// Display metadata changed while identity remained stable.
    Renamed,
    /// The refreshed descriptor was identical.
    Unchanged,
}

/// Explicit Link Audio lifecycle owned by the provider.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LinkAudioLifecycle {
    /// Audio exchange is disabled while ordinary Link may remain active.
    #[default]
    Disabled,
    /// Link Audio discovery and exchange are enabled.
    Enabled,
    /// The provider has stopped and cannot be restarted.
    Stopped,
}

/// Shape of one signed interleaved audio buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkAudioFormat {
    /// Whole interleaved frames.
    pub frames: usize,
    /// Logical channels per frame.
    pub channels: u16,
    /// Sender sample rate in hertz.
    pub sample_rate_hz: u32,
}

impl LinkAudioFormat {
    /// Validate the shape and return its exact sample count.
    pub fn sample_count(self) -> Result<usize, LinkAudioError> {
        if self.frames == 0 {
            return Err(LinkAudioError::InvalidFormat(
                "buffer must contain at least one frame",
            ));
        }
        if self.channels == 0 {
            return Err(LinkAudioError::InvalidFormat(
                "buffer must contain at least one channel",
            ));
        }
        if self.sample_rate_hz == 0 {
            return Err(LinkAudioError::InvalidFormat(
                "sample rate must be positive",
            ));
        }
        self.frames
            .checked_mul(usize::from(self.channels))
            .ok_or(LinkAudioError::InvalidFormat(
                "sample count overflowed usize",
            ))
    }

    /// Build Neume's existing bounded clock-domain adaptation configuration.
    ///
    /// This hook deliberately returns the neutral runtime primitive. The Link
    /// provider does not contain a second resampler.
    pub fn adaptation_config(
        self,
        output_rate_hz: u32,
        tuning: AsyncBridgeTuning,
    ) -> Result<AsyncBridgeConfig, AsyncBridgeError> {
        AsyncBridgeConfig {
            channels: self.channels,
            input_rate_hz: self.sample_rate_hz,
            output_rate_hz,
            tuning,
        }
        .validate()
    }
}

/// Receiver-local beat mapping for a remote buffer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LinkAudioBeatMapping {
    /// Both boundaries mapped through one captured local session state.
    Mapped {
        /// Local Link beat at the first frame.
        begin_beat: f64,
        /// Local Link beat immediately after the final frame.
        end_beat: f64,
    },
    /// The buffer came from a different Link session and cannot be aligned.
    ForeignSession,
}

/// Local session-state capture used for begin and end beat mapping.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LinkAudioMappingCapture {
    /// Link host time represented by the captured state.
    pub host_time_micros: i64,
    /// Quantum supplied to both boundary mapping calls.
    pub quantum: f64,
}

/// Timing and identity attached to one Link Audio buffer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LinkAudioBufferMetadata {
    /// Exact selected channel, never inferred from a name.
    pub channel_id: LinkAudioChannelId,
    /// Source buffer shape.
    pub format: LinkAudioFormat,
    /// Sender sequence number used for dropout detection.
    pub count: u64,
    /// Link session that produced the buffer.
    pub session_id: LinkAudioSessionId,
    /// Sender session beat at the buffer boundary.
    pub session_beat_time: f64,
    /// Sender tempo captured with the buffer.
    pub tempo: f64,
    /// Receiver-local begin and end beat mapping.
    pub beat_mapping: LinkAudioBeatMapping,
    /// One local captured state shared by begin and end mapping, when mapped.
    pub mapping_capture: Option<LinkAudioMappingCapture>,
}

impl LinkAudioBufferMetadata {
    fn validate(self, samples: usize) -> Result<(), LinkAudioError> {
        if self.format.sample_count()? != samples {
            return Err(LinkAudioError::InvalidFormat(
                "sample length does not match frames times channels",
            ));
        }
        if !(self.session_beat_time.is_finite() && self.tempo.is_finite() && self.tempo > 0.0) {
            return Err(LinkAudioError::InvalidTimestamp);
        }
        match (self.beat_mapping, self.mapping_capture) {
            (
                LinkAudioBeatMapping::Mapped {
                    begin_beat,
                    end_beat,
                },
                Some(capture),
            ) if begin_beat.is_finite()
                && end_beat.is_finite()
                && end_beat >= begin_beat
                && capture.quantum.is_finite()
                && capture.quantum > 0.0 => {}
            (LinkAudioBeatMapping::ForeignSession, Some(capture))
                if capture.quantum.is_finite() && capture.quantum > 0.0 => {}
            (LinkAudioBeatMapping::ForeignSession, None) => {}
            _ => return Err(LinkAudioError::InvalidTimestamp),
        }
        Ok(())
    }
}

#[derive(Debug)]
struct AudioPacket {
    metadata: LinkAudioBufferMetadata,
    samples: Box<[i16]>,
    used_samples: usize,
}

/// Direction counted by a bounded audio queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkAudioQueueDirection {
    /// Buffers copied from a Link-managed source callback.
    Incoming,
    /// Rendered buffers awaiting a native sink commit.
    Outgoing,
}

#[derive(Debug, Default)]
struct LinkAudioTelemetryInner {
    incoming_buffers: AtomicU64,
    outgoing_buffers: AtomicU64,
    dequeued_buffers: AtomicU64,
    overflow_buffers: AtomicU64,
    oversized_buffers: AtomicU64,
    dropout_events: AtomicU64,
    dropped_remote_buffers: AtomicU64,
    reconnects: AtomicU64,
    disconnects: AtomicU64,
    out_of_order_buffers: AtomicU64,
    rejected_target_changes: AtomicU64,
    selection_changes: AtomicU64,
}

/// Lock-free provider telemetry shared by callback, audio, and control code.
#[derive(Clone, Debug, Default)]
pub struct LinkAudioTelemetry {
    inner: Arc<LinkAudioTelemetryInner>,
}

impl LinkAudioTelemetry {
    /// Read one diagnostic snapshot without blocking a callback.
    #[must_use]
    pub fn snapshot(&self) -> LinkAudioTelemetrySnapshot {
        LinkAudioTelemetrySnapshot {
            incoming_buffers: self.inner.incoming_buffers.load(Ordering::Relaxed),
            outgoing_buffers: self.inner.outgoing_buffers.load(Ordering::Relaxed),
            dequeued_buffers: self.inner.dequeued_buffers.load(Ordering::Relaxed),
            overflow_buffers: self.inner.overflow_buffers.load(Ordering::Relaxed),
            oversized_buffers: self.inner.oversized_buffers.load(Ordering::Relaxed),
            dropout_events: self.inner.dropout_events.load(Ordering::Relaxed),
            dropped_remote_buffers: self.inner.dropped_remote_buffers.load(Ordering::Relaxed),
            reconnects: self.inner.reconnects.load(Ordering::Relaxed),
            disconnects: self.inner.disconnects.load(Ordering::Relaxed),
            out_of_order_buffers: self.inner.out_of_order_buffers.load(Ordering::Relaxed),
            rejected_target_changes: self.inner.rejected_target_changes.load(Ordering::Relaxed),
            selection_changes: self.inner.selection_changes.load(Ordering::Relaxed),
        }
    }
}

/// Counters that distinguish capacity, network continuity, and selection failures.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LinkAudioTelemetrySnapshot {
    /// Source callback buffers accepted into the fixed pool.
    pub incoming_buffers: u64,
    /// Rendered buffers accepted into the fixed pool.
    pub outgoing_buffers: u64,
    /// Buffers removed from either fixed queue.
    pub dequeued_buffers: u64,
    /// Buffers rejected because every preallocated slot was occupied.
    pub overflow_buffers: u64,
    /// Buffers rejected because they exceeded the configured sample bound.
    pub oversized_buffers: u64,
    /// Discontinuity events in the remote sequence counter.
    pub dropout_events: u64,
    /// Exact remote sequence positions skipped across all dropout events.
    pub dropped_remote_buffers: u64,
    /// Selected channel or session reconnections.
    pub reconnects: u64,
    /// Selected channel disconnects.
    pub disconnects: u64,
    /// Duplicate or decreasing remote sequence counters.
    pub out_of_order_buffers: u64,
    /// Buffers or controls rejected rather than switching IDs silently.
    pub rejected_target_changes: u64,
    /// Explicit publish or subscribe selection changes.
    pub selection_changes: u64,
}

/// Fixed-capacity pool and ready queue for signed interleaved buffers.
///
/// Construction allocates every packet and sample slice. `try_enqueue` and
/// `try_dequeue` use only bounded lock-free queue operations and copies.
pub struct BoundedLinkAudioQueue {
    direction: LinkAudioQueueDirection,
    max_samples: usize,
    free: ArrayQueue<Box<AudioPacket>>,
    ready: ArrayQueue<Box<AudioPacket>>,
    telemetry: LinkAudioTelemetry,
}

impl BoundedLinkAudioQueue {
    /// Preallocate every slot and its maximum sample storage.
    pub fn new(
        direction: LinkAudioQueueDirection,
        capacity: usize,
        max_samples: usize,
        telemetry: LinkAudioTelemetry,
    ) -> Result<Self, LinkAudioError> {
        if capacity == 0 {
            return Err(LinkAudioError::InvalidQueue(
                "queue capacity must be positive",
            ));
        }
        if max_samples == 0 {
            return Err(LinkAudioError::InvalidQueue(
                "maximum sample count must be positive",
            ));
        }
        let free = ArrayQueue::new(capacity);
        for _ in 0..capacity {
            let packet = Box::new(AudioPacket {
                metadata: placeholder_metadata(),
                samples: vec![0; max_samples].into_boxed_slice(),
                used_samples: 0,
            });
            free.push(packet)
                .expect("new queue has one slot for every preallocated packet");
        }
        Ok(Self {
            direction,
            max_samples,
            free,
            ready: ArrayQueue::new(capacity),
            telemetry,
        })
    }

    /// Copy one buffer into a preallocated slot without blocking or allocating.
    pub fn try_enqueue(
        &self,
        metadata: LinkAudioBufferMetadata,
        samples: &[i16],
    ) -> Result<(), LinkAudioError> {
        metadata.validate(samples.len())?;
        if samples.len() > self.max_samples {
            self.telemetry
                .inner
                .oversized_buffers
                .fetch_add(1, Ordering::Relaxed);
            return Err(LinkAudioError::BufferTooLarge {
                samples: samples.len(),
                max_samples: self.max_samples,
            });
        }
        let Some(mut packet) = self.free.pop() else {
            self.telemetry
                .inner
                .overflow_buffers
                .fetch_add(1, Ordering::Relaxed);
            return Err(LinkAudioError::QueueFull);
        };
        packet.metadata = metadata;
        packet.used_samples = samples.len();
        packet.samples[..samples.len()].copy_from_slice(samples);
        if let Err(packet) = self.ready.push(packet) {
            self.free
                .push(packet)
                .expect("a packet removed from the free queue can be returned");
            self.telemetry
                .inner
                .overflow_buffers
                .fetch_add(1, Ordering::Relaxed);
            return Err(LinkAudioError::QueueFull);
        }
        let counter = match self.direction {
            LinkAudioQueueDirection::Incoming => &self.telemetry.inner.incoming_buffers,
            LinkAudioQueueDirection::Outgoing => &self.telemetry.inner.outgoing_buffers,
        };
        counter.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    /// Borrow the next packet until the returned lease is dropped.
    #[must_use]
    pub fn try_dequeue(&self) -> Option<LinkAudioBufferLease<'_>> {
        let packet = self.ready.pop()?;
        self.telemetry
            .inner
            .dequeued_buffers
            .fetch_add(1, Ordering::Relaxed);
        Some(LinkAudioBufferLease {
            queue: self,
            packet: Some(packet),
        })
    }

    /// Fixed packet capacity.
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.ready.capacity()
    }

    /// Maximum signed samples in one packet.
    #[must_use]
    pub const fn max_samples(&self) -> usize {
        self.max_samples
    }

    /// Number of packets waiting for a consumer.
    #[must_use]
    pub fn ready_len(&self) -> usize {
        self.ready.len()
    }
}

/// Borrowed buffer that automatically returns its storage to the fixed pool.
pub struct LinkAudioBufferLease<'a> {
    queue: &'a BoundedLinkAudioQueue,
    packet: Option<Box<AudioPacket>>,
}

impl LinkAudioBufferLease<'_> {
    /// Immutable timing and identity metadata.
    #[must_use]
    pub fn metadata(&self) -> LinkAudioBufferMetadata {
        self.packet
            .as_ref()
            .expect("lease owns one packet")
            .metadata
    }

    /// Exact signed interleaved samples copied from the callback or renderer.
    #[must_use]
    pub fn samples(&self) -> &[i16] {
        let packet = self.packet.as_ref().expect("lease owns one packet");
        &packet.samples[..packet.used_samples]
    }
}

impl Drop for LinkAudioBufferLease<'_> {
    fn drop(&mut self) {
        let packet = self.packet.take().expect("lease owns one packet");
        self.queue
            .free
            .push(packet)
            .expect("leased packet has a reserved pool position");
    }
}

/// Opaque record proving one render used one captured session state.
#[derive(Debug, PartialEq)]
pub struct LinkAudioRenderCapture {
    generation: u64,
    channel_id: LinkAudioChannelId,
    session_id: LinkAudioSessionId,
    host_time_micros: i64,
    begin_beat: f64,
    tempo: f64,
    quantum: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ActiveCapture {
    generation: u64,
    channel_id: LinkAudioChannelId,
    session_id: LinkAudioSessionId,
    host_time_micros: i64,
    begin_beat: f64,
    tempo: f64,
    quantum: f64,
}

impl From<&LinkAudioRenderCapture> for ActiveCapture {
    fn from(value: &LinkAudioRenderCapture) -> Self {
        Self {
            generation: value.generation,
            channel_id: value.channel_id,
            session_id: value.session_id,
            host_time_micros: value.host_time_micros,
            begin_beat: value.begin_beat,
            tempo: value.tempo,
            quantum: value.quantum,
        }
    }
}

/// Timing captured from the shared Link object before a native publisher is rendered.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NativeLinkAudioRenderStamp {
    /// Persistent channel receiving the eventual commit.
    pub channel_id: LinkAudioChannelId,
    /// Link host time corresponding to the first frame.
    pub host_time_micros: i64,
    /// Beat mapped through the captured audio session state.
    pub begin_beat: f64,
    /// Tempo in the same captured state.
    pub tempo: f64,
    /// Quantum used for beat mapping and native commit.
    pub quantum: f64,
}

/// Native publisher backed by one `LinkAudioSink` on the provider's shared Link object.
///
/// Construct it outside the audio callback, then move its unique owner to the audio
/// thread. Retaining a buffer, writing its samples, and committing it allocate nothing.
pub struct NativeLinkAudioPublisher {
    link: Arc<AblLink>,
    sink: AudioSink,
    state: SessionState,
    channel_id: LinkAudioChannelId,
    telemetry: LinkAudioTelemetry,
}

impl NativeLinkAudioPublisher {
    pub(crate) fn new(
        link: Arc<AblLink>,
        name: &LinkAudioName,
        max_samples: usize,
    ) -> Result<Self, LinkAudioError> {
        let sink = AudioSink::new(&link, name.as_str(), max_samples)?;
        let channel_id = LinkAudioChannelId::from_bytes(sink.id().bytes());
        Ok(Self {
            link,
            sink,
            state: SessionState::new(),
            channel_id,
            telemetry: LinkAudioTelemetry::default(),
        })
    }

    /// Persistent ID read directly from the underlying sink.
    #[must_use]
    pub const fn id(&self) -> LinkAudioChannelId {
        self.channel_id
    }

    /// Current mutable display name.
    pub fn name(&self) -> Result<LinkAudioName, LinkAudioError> {
        LinkAudioName::new(self.sink.name()?)
    }

    /// Rename this publisher without changing its persistent identity.
    pub fn set_name(&mut self, name: &LinkAudioName) -> Result<(), LinkAudioError> {
        self.sink.set_name(name.as_str())?;
        debug_assert_eq!(self.channel_id.bytes(), self.sink.id().bytes());
        Ok(())
    }

    /// Current maximum signed sample capacity.
    #[must_use]
    pub fn max_samples(&self) -> usize {
        self.sink.max_samples()
    }

    /// Increase the native capacity used for future retained buffers.
    pub fn request_max_samples(&self, max_samples: usize) -> Result<(), LinkAudioError> {
        self.sink.request_max_samples(max_samples)?;
        Ok(())
    }

    /// Capture at the current Link clock and retain one native buffer.
    pub fn begin_buffer(
        &mut self,
        quantum: f64,
    ) -> Result<Option<NativeLinkAudioWrite<'_>>, LinkAudioError> {
        self.begin_buffer_at(self.link.clock_micros(), quantum)
    }

    /// Capture at an audio-device host time and retain one native buffer.
    ///
    /// The returned write keeps the exact captured `SessionState` borrowed until
    /// commit, so selection or timing cannot be replaced between rendering and send.
    pub fn begin_buffer_at(
        &mut self,
        host_time_micros: i64,
        quantum: f64,
    ) -> Result<Option<NativeLinkAudioWrite<'_>>, LinkAudioError> {
        if !(quantum.is_finite() && quantum > 0.0) {
            return Err(LinkAudioError::InvalidTimestamp);
        }
        let Self {
            link,
            sink,
            state,
            channel_id,
            telemetry,
        } = self;
        link.capture_audio_session_state(state);
        let stamp = NativeLinkAudioRenderStamp {
            channel_id: *channel_id,
            host_time_micros,
            begin_beat: state.beat_at_time(host_time_micros, quantum),
            tempo: state.tempo(),
            quantum,
        };
        if !(stamp.begin_beat.is_finite() && stamp.tempo.is_finite() && stamp.tempo > 0.0) {
            return Err(LinkAudioError::InvalidTimestamp);
        }
        let Some(buffer) = sink.retain_buffer() else {
            return Ok(None);
        };
        Ok(Some(NativeLinkAudioWrite {
            buffer,
            state,
            stamp,
            telemetry,
        }))
    }

    /// Shared counters for successful commits and rejected shapes.
    #[must_use]
    pub const fn telemetry(&self) -> &LinkAudioTelemetry {
        &self.telemetry
    }
}

/// One preallocated native publisher buffer tied to one captured session state.
pub struct NativeLinkAudioWrite<'publisher> {
    buffer: AudioSinkBuffer<'publisher>,
    state: &'publisher SessionState,
    stamp: NativeLinkAudioRenderStamp,
    telemetry: &'publisher LinkAudioTelemetry,
}

impl NativeLinkAudioWrite<'_> {
    /// Timing and identity captured before rendering.
    #[must_use]
    pub const fn stamp(&self) -> NativeLinkAudioRenderStamp {
        self.stamp
    }

    /// Complete preallocated signed sample storage.
    pub fn samples_mut(&mut self) -> &mut [i16] {
        self.buffer.samples_mut()
    }

    /// Commit exactly `format.frames * format.channels` samples.
    pub fn commit(self, format: LinkAudioFormat) -> Result<(), LinkAudioError> {
        let samples = format.sample_count()?;
        if !matches!(format.channels, 1 | 2) || samples > self.buffer.max_samples() {
            self.telemetry
                .inner
                .oversized_buffers
                .fetch_add(1, Ordering::Relaxed);
            return Err(LinkAudioError::InvalidFormat(
                "native Link Audio supports only mono or stereo within retained capacity",
            ));
        }
        self.buffer.commit(
            self.state,
            self.stamp.begin_beat,
            self.stamp.quantum,
            format.frames,
            usize::from(format.channels),
            format.sample_rate_hz,
        )?;
        self.telemetry
            .inner
            .outgoing_buffers
            .fetch_add(1, Ordering::Relaxed);
        Ok(())
    }
}

#[derive(Debug, Default)]
struct NativeReceiveContinuity {
    initialized: AtomicBool,
    session: AtomicU64,
    count: AtomicU64,
}

impl NativeReceiveContinuity {
    fn observe(
        &self,
        session: LinkAudioSessionId,
        count: u64,
        telemetry: &LinkAudioTelemetry,
    ) -> Result<(), LinkAudioError> {
        let session = u64::from_ne_bytes(session.bytes());
        if self.initialized.load(Ordering::Relaxed) {
            let previous_session = self.session.load(Ordering::Relaxed);
            let previous_count = self.count.load(Ordering::Relaxed);
            if previous_session != session {
                telemetry.inner.reconnects.fetch_add(1, Ordering::Relaxed);
            } else if count <= previous_count {
                telemetry
                    .inner
                    .out_of_order_buffers
                    .fetch_add(1, Ordering::Relaxed);
                return Err(LinkAudioError::OutOfOrder {
                    previous: previous_count,
                    received: count,
                });
            } else if count > previous_count.saturating_add(1) {
                telemetry
                    .inner
                    .dropout_events
                    .fetch_add(1, Ordering::Relaxed);
                telemetry
                    .inner
                    .dropped_remote_buffers
                    .fetch_add(count - previous_count - 1, Ordering::Relaxed);
            }
        }
        self.session.store(session, Ordering::Relaxed);
        self.count.store(count, Ordering::Relaxed);
        self.initialized.store(true, Ordering::Relaxed);
        Ok(())
    }
}

struct NativeCallbackGuard<'flag>(&'flag AtomicBool);

impl Drop for NativeCallbackGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// Native exact-ID subscription with a fixed, preallocated callback queue.
pub struct NativeLinkAudioSubscriber {
    source: AudioSource,
    channel_id: LinkAudioChannelId,
    incoming: Arc<BoundedLinkAudioQueue>,
    telemetry: LinkAudioTelemetry,
}

impl NativeLinkAudioSubscriber {
    pub(crate) fn new(
        link: &Arc<AblLink>,
        channel_id: LinkAudioChannelId,
        queue_capacity: usize,
        max_samples: usize,
        quantum: f64,
    ) -> Result<Self, LinkAudioError> {
        if !(quantum.is_finite() && quantum > 0.0) {
            return Err(LinkAudioError::InvalidTimestamp);
        }
        let telemetry = LinkAudioTelemetry::default();
        let incoming = Arc::new(BoundedLinkAudioQueue::new(
            LinkAudioQueueDirection::Incoming,
            queue_capacity,
            max_samples,
            telemetry.clone(),
        )?);
        let states = Arc::new(ArrayQueue::new(1));
        assert!(
            states.push(SessionState::new()).is_ok(),
            "one preallocated state fits an empty one-slot pool"
        );
        let callback_active = Arc::new(AtomicBool::new(false));
        let continuity = Arc::new(NativeReceiveContinuity::default());

        let callback_link = Arc::clone(link);
        let callback_queue = Arc::clone(&incoming);
        let callback_states = Arc::clone(&states);
        let callback_active_flag = Arc::clone(&callback_active);
        let callback_continuity = Arc::clone(&continuity);
        let callback_telemetry = telemetry.clone();
        let source = AudioSource::new(
            link,
            rusty_link::AudioChannelId::from_bytes(channel_id.bytes()),
            move |buffer| {
                if callback_active_flag.swap(true, Ordering::AcqRel) {
                    callback_telemetry
                        .inner
                        .overflow_buffers
                        .fetch_add(1, Ordering::Relaxed);
                    return;
                }
                let _guard = NativeCallbackGuard(&callback_active_flag);
                let Some(mut state) = callback_states.pop() else {
                    callback_telemetry
                        .inner
                        .overflow_buffers
                        .fetch_add(1, Ordering::Relaxed);
                    return;
                };
                callback_link.capture_audio_session_state(&mut state);
                let host_time_micros = callback_link.clock_micros();
                let info = buffer.info;
                let session_id = LinkAudioSessionId::from_bytes(info.session_id.bytes());
                let shape = u16::try_from(info.channels)
                    .ok()
                    .filter(|channels| matches!(channels, 1 | 2))
                    .map(|channels| LinkAudioFormat {
                        frames: info.frames,
                        channels,
                        sample_rate_hz: info.sample_rate,
                    });
                if let Some(format) = shape {
                    let begin = info.begin_beats(&state, quantum);
                    let end = info.end_beats(&state, quantum);
                    let beat_mapping = match (begin, end) {
                        (Some(begin_beat), Some(end_beat)) => LinkAudioBeatMapping::Mapped {
                            begin_beat,
                            end_beat,
                        },
                        _ => LinkAudioBeatMapping::ForeignSession,
                    };
                    let metadata = LinkAudioBufferMetadata {
                        channel_id,
                        format,
                        count: info.count,
                        session_id,
                        session_beat_time: info.session_beat_time,
                        tempo: info.tempo,
                        beat_mapping,
                        mapping_capture: Some(LinkAudioMappingCapture {
                            host_time_micros,
                            quantum,
                        }),
                    };
                    if callback_continuity
                        .observe(session_id, info.count, &callback_telemetry)
                        .is_ok()
                    {
                        let _ = callback_queue.try_enqueue(metadata, buffer.samples());
                    }
                } else {
                    callback_telemetry
                        .inner
                        .oversized_buffers
                        .fetch_add(1, Ordering::Relaxed);
                }
                let returned = callback_states.push(state);
                debug_assert!(returned.is_ok());
            },
        )?;
        debug_assert_eq!(source.id().bytes(), channel_id.bytes());
        Ok(Self {
            source,
            channel_id,
            incoming,
            telemetry,
        })
    }

    /// Persistent remote channel selected by this source.
    #[must_use]
    pub const fn id(&self) -> LinkAudioChannelId {
        self.channel_id
    }

    /// Remove the next callback packet without blocking.
    #[must_use]
    pub fn try_receive(&self) -> Option<LinkAudioBufferLease<'_>> {
        self.incoming.try_dequeue()
    }

    /// Shared callback, continuity, and queue counters.
    #[must_use]
    pub const fn telemetry(&self) -> &LinkAudioTelemetry {
        &self.telemetry
    }

    /// Confirm that the native source remains bound to the selected exact ID.
    #[must_use]
    pub fn native_id_matches(&self) -> bool {
        self.source.id().bytes() == self.channel_id.bytes()
    }
}

/// Safe backend contract and deterministic simulator for Link Audio behavior.
///
/// A future native adapter can feed this state from channel and source
/// callbacks. It must not invoke user code from those callbacks. The simulator
/// is intentionally named so it cannot be mistaken for external Link evidence.
pub struct SimulatedLinkAudioProvider {
    lifecycle: LinkAudioLifecycle,
    local_peer: LinkAudioPeer,
    publishers: BTreeMap<LinkAudioChannelId, LinkAudioChannel>,
    remote_channels: BTreeMap<LinkAudioChannelId, LinkAudioChannel>,
    selected_publisher: Option<LinkAudioChannelId>,
    selected_subscriber: Option<LinkAudioChannelId>,
    subscriber_online: bool,
    subscriber_was_connected: bool,
    last_remote_count: Option<(LinkAudioSessionId, u64)>,
    capture_generation: u64,
    active_capture: Option<ActiveCapture>,
    outgoing_count: u64,
    incoming: BoundedLinkAudioQueue,
    outgoing: BoundedLinkAudioQueue,
    telemetry: LinkAudioTelemetry,
}

impl SimulatedLinkAudioProvider {
    /// Construct a fully bounded deterministic backend contract.
    pub fn new(
        local_peer: LinkAudioPeer,
        queue_capacity: usize,
        max_samples: usize,
    ) -> Result<Self, LinkAudioError> {
        let telemetry = LinkAudioTelemetry::default();
        Ok(Self {
            lifecycle: LinkAudioLifecycle::Disabled,
            local_peer,
            publishers: BTreeMap::new(),
            remote_channels: BTreeMap::new(),
            selected_publisher: None,
            selected_subscriber: None,
            subscriber_online: false,
            subscriber_was_connected: false,
            last_remote_count: None,
            capture_generation: 0,
            active_capture: None,
            outgoing_count: 0,
            incoming: BoundedLinkAudioQueue::new(
                LinkAudioQueueDirection::Incoming,
                queue_capacity,
                max_samples,
                telemetry.clone(),
            )?,
            outgoing: BoundedLinkAudioQueue::new(
                LinkAudioQueueDirection::Outgoing,
                queue_capacity,
                max_samples,
                telemetry.clone(),
            )?,
            telemetry,
        })
    }

    /// Current provider-owned Link Audio lifecycle.
    #[must_use]
    pub const fn lifecycle(&self) -> LinkAudioLifecycle {
        self.lifecycle
    }

    /// Current persistent local peer identity and mutable name.
    #[must_use]
    pub const fn local_peer(&self) -> &LinkAudioPeer {
        &self.local_peer
    }

    /// Iterate local publishers in persistent ID order.
    pub fn publishers(&self) -> impl ExactSizeIterator<Item = &LinkAudioChannel> {
        self.publishers.values()
    }

    /// Iterate discovered remote channels in persistent ID order.
    pub fn remote_channels(&self) -> impl ExactSizeIterator<Item = &LinkAudioChannel> {
        self.remote_channels.values()
    }

    /// Rename the local peer without changing its identity.
    pub fn set_peer_name(&mut self, name: &LinkAudioName) -> Result<(), LinkAudioError> {
        self.ensure_not_stopped()?;
        self.local_peer.name = name.clone();
        for channel in self.publishers.values_mut() {
            channel.peer_name = name.clone();
        }
        Ok(())
    }

    /// Enable discovery and audio exchange.
    pub fn enable(&mut self) -> Result<(), LinkAudioError> {
        self.ensure_not_stopped()?;
        self.lifecycle = LinkAudioLifecycle::Enabled;
        self.refresh_selected_online_state();
        Ok(())
    }

    /// Disable Link Audio without changing ordinary Link state or selections.
    pub fn disable(&mut self) -> Result<(), LinkAudioError> {
        self.ensure_not_stopped()?;
        if self.subscriber_online {
            self.telemetry
                .inner
                .disconnects
                .fetch_add(1, Ordering::Relaxed);
        }
        self.lifecycle = LinkAudioLifecycle::Disabled;
        self.subscriber_online = false;
        self.active_capture = None;
        Ok(())
    }

    /// Stop the shared provider lifecycle permanently.
    pub fn stop(&mut self) {
        if self.subscriber_online {
            self.telemetry
                .inner
                .disconnects
                .fetch_add(1, Ordering::Relaxed);
        }
        self.lifecycle = LinkAudioLifecycle::Stopped;
        self.subscriber_online = false;
        self.active_capture = None;
    }

    /// Announce or rename one local publisher under its persistent ID.
    pub fn upsert_publisher(
        &mut self,
        id: LinkAudioChannelId,
        name: LinkAudioName,
    ) -> Result<ChannelCatalogChange, LinkAudioError> {
        self.ensure_not_stopped()?;
        let descriptor = LinkAudioChannel {
            id,
            name,
            peer_id: self.local_peer.id,
            peer_name: self.local_peer.name.clone(),
        };
        Ok(upsert_channel(&mut self.publishers, descriptor))
    }

    /// Refresh one discovered remote channel by persistent identity.
    pub fn upsert_remote_channel(
        &mut self,
        channel: LinkAudioChannel,
    ) -> Result<ChannelCatalogChange, LinkAudioError> {
        self.ensure_not_stopped()?;
        let id = channel.id;
        let change = upsert_channel(&mut self.remote_channels, channel);
        if self.selected_subscriber == Some(id)
            && self.lifecycle == LinkAudioLifecycle::Enabled
            && !self.subscriber_online
        {
            if self.subscriber_was_connected {
                self.telemetry
                    .inner
                    .reconnects
                    .fetch_add(1, Ordering::Relaxed);
            }
            self.subscriber_online = true;
            self.subscriber_was_connected = true;
            self.last_remote_count = None;
        }
        Ok(change)
    }

    /// Mark one discovered remote channel absent without selecting a replacement.
    pub fn remove_remote_channel(
        &mut self,
        id: LinkAudioChannelId,
    ) -> Result<Option<LinkAudioChannel>, LinkAudioError> {
        self.ensure_not_stopped()?;
        let removed = self.remote_channels.remove(&id);
        if removed.is_some() && self.selected_subscriber == Some(id) && self.subscriber_online {
            self.subscriber_online = false;
            self.last_remote_count = None;
            self.telemetry
                .inner
                .disconnects
                .fetch_add(1, Ordering::Relaxed);
        }
        Ok(removed)
    }

    /// Select a local publisher by persistent ID.
    pub fn select_publisher(
        &mut self,
        id: Option<LinkAudioChannelId>,
    ) -> Result<(), LinkAudioError> {
        self.ensure_not_stopped()?;
        if self.active_capture.is_some() {
            self.telemetry
                .inner
                .rejected_target_changes
                .fetch_add(1, Ordering::Relaxed);
            return Err(LinkAudioError::CaptureInProgress);
        }
        if let Some(id) = id
            && !self.publishers.contains_key(&id)
        {
            return Err(LinkAudioError::UnknownPublisher(id));
        }
        if self.selected_publisher != id {
            self.selected_publisher = id;
            self.telemetry
                .inner
                .selection_changes
                .fetch_add(1, Ordering::Relaxed);
        }
        Ok(())
    }

    /// Select a discovered subscriber channel by persistent ID.
    pub fn select_subscriber(
        &mut self,
        id: Option<LinkAudioChannelId>,
    ) -> Result<(), LinkAudioError> {
        self.ensure_not_stopped()?;
        if let Some(id) = id
            && !self.remote_channels.contains_key(&id)
        {
            return Err(LinkAudioError::UnknownRemoteChannel(id));
        }
        if self.selected_subscriber != id {
            if self.subscriber_online {
                self.telemetry
                    .inner
                    .disconnects
                    .fetch_add(1, Ordering::Relaxed);
            }
            self.selected_subscriber = id;
            self.subscriber_online = false;
            self.subscriber_was_connected = false;
            self.last_remote_count = None;
            self.telemetry
                .inner
                .selection_changes
                .fetch_add(1, Ordering::Relaxed);
            self.refresh_selected_online_state();
        }
        Ok(())
    }

    /// Persistent publisher selection, if any.
    #[must_use]
    pub const fn selected_publisher(&self) -> Option<LinkAudioChannelId> {
        self.selected_publisher
    }

    /// Persistent subscriber selection, even while temporarily disconnected.
    #[must_use]
    pub const fn selected_subscriber(&self) -> Option<LinkAudioChannelId> {
        self.selected_subscriber
    }

    /// Whether the selected subscriber ID is currently discovered and enabled.
    #[must_use]
    pub const fn subscriber_online(&self) -> bool {
        self.subscriber_online
    }

    /// Begin one render transaction from one captured session-state snapshot.
    pub fn begin_render(
        &mut self,
        session_id: LinkAudioSessionId,
        host_time_micros: i64,
        begin_beat: f64,
        tempo: f64,
        quantum: f64,
    ) -> Result<LinkAudioRenderCapture, LinkAudioError> {
        self.ensure_enabled()?;
        let channel_id = self
            .selected_publisher
            .ok_or(LinkAudioError::NoPublisherSelected)?;
        if self.active_capture.is_some() {
            return Err(LinkAudioError::CaptureInProgress);
        }
        if !(begin_beat.is_finite()
            && tempo.is_finite()
            && tempo > 0.0
            && quantum.is_finite()
            && quantum > 0.0)
        {
            return Err(LinkAudioError::InvalidTimestamp);
        }
        self.capture_generation = self.capture_generation.wrapping_add(1);
        let capture = LinkAudioRenderCapture {
            generation: self.capture_generation,
            channel_id,
            session_id,
            host_time_micros,
            begin_beat,
            tempo,
            quantum,
        };
        self.active_capture = Some(ActiveCapture::from(&capture));
        Ok(capture)
    }

    /// Commit samples using the exact capture returned before rendering.
    #[allow(clippy::needless_pass_by_value)]
    pub fn commit_render(
        &mut self,
        capture: LinkAudioRenderCapture,
        format: LinkAudioFormat,
        samples: &[i16],
    ) -> Result<(), LinkAudioError> {
        self.ensure_enabled()?;
        let expected = self
            .active_capture
            .take()
            .ok_or(LinkAudioError::NoActiveCapture)?;
        let LinkAudioRenderCapture {
            generation,
            channel_id,
            session_id,
            host_time_micros,
            begin_beat,
            tempo,
            quantum,
        } = capture;
        let actual = ActiveCapture {
            generation,
            channel_id,
            session_id,
            host_time_micros,
            begin_beat,
            tempo,
            quantum,
        };
        if expected != actual || self.selected_publisher != Some(channel_id) {
            self.telemetry
                .inner
                .rejected_target_changes
                .fetch_add(1, Ordering::Relaxed);
            return Err(LinkAudioError::StaleCapture);
        }
        let frames_as_seconds = format.frames as f64 / f64::from(format.sample_rate_hz);
        let end_beat = begin_beat + frames_as_seconds * tempo / 60.0;
        let metadata = LinkAudioBufferMetadata {
            channel_id,
            format,
            count: self.outgoing_count,
            session_id,
            session_beat_time: begin_beat,
            tempo,
            beat_mapping: LinkAudioBeatMapping::Mapped {
                begin_beat,
                end_beat,
            },
            mapping_capture: Some(LinkAudioMappingCapture {
                host_time_micros,
                quantum,
            }),
        };
        self.outgoing.try_enqueue(metadata, samples)?;
        self.outgoing_count = self.outgoing_count.wrapping_add(1);
        Ok(())
    }

    /// Simulate the minimal work a native source callback may perform.
    ///
    /// The call validates the selected ID, checks sequence continuity, and
    /// copies into the fixed pool. It never invokes application or audio code.
    pub fn receive_callback(
        &mut self,
        metadata: LinkAudioBufferMetadata,
        samples: &[i16],
    ) -> Result<(), LinkAudioError> {
        self.ensure_enabled()?;
        metadata.validate(samples.len())?;
        let selected = self
            .selected_subscriber
            .ok_or(LinkAudioError::NoSubscriberSelected)?;
        if selected != metadata.channel_id {
            self.telemetry
                .inner
                .rejected_target_changes
                .fetch_add(1, Ordering::Relaxed);
            return Err(LinkAudioError::TargetMismatch {
                selected,
                received: metadata.channel_id,
            });
        }
        if !self.subscriber_online {
            return Err(LinkAudioError::SubscriberOffline(selected));
        }
        self.observe_remote_count(metadata.session_id, metadata.count)?;
        self.incoming.try_enqueue(metadata, samples)
    }

    /// Remove one received packet from the callback queue.
    #[must_use]
    pub fn try_receive(&self) -> Option<LinkAudioBufferLease<'_>> {
        self.incoming.try_dequeue()
    }

    /// Remove one rendered packet for a future native sink adapter.
    #[must_use]
    pub fn try_take_rendered(&self) -> Option<LinkAudioBufferLease<'_>> {
        self.outgoing.try_dequeue()
    }

    /// Shared telemetry for queues, continuity, and lifecycle.
    #[must_use]
    pub const fn telemetry(&self) -> &LinkAudioTelemetry {
        &self.telemetry
    }

    fn observe_remote_count(
        &mut self,
        session_id: LinkAudioSessionId,
        count: u64,
    ) -> Result<(), LinkAudioError> {
        if let Some((previous_session, previous_count)) = self.last_remote_count {
            if previous_session != session_id {
                self.telemetry
                    .inner
                    .reconnects
                    .fetch_add(1, Ordering::Relaxed);
            } else if count <= previous_count {
                self.telemetry
                    .inner
                    .out_of_order_buffers
                    .fetch_add(1, Ordering::Relaxed);
                return Err(LinkAudioError::OutOfOrder {
                    previous: previous_count,
                    received: count,
                });
            } else if count > previous_count.saturating_add(1) {
                self.telemetry
                    .inner
                    .dropout_events
                    .fetch_add(1, Ordering::Relaxed);
                self.telemetry
                    .inner
                    .dropped_remote_buffers
                    .fetch_add(count - previous_count - 1, Ordering::Relaxed);
            }
        }
        self.last_remote_count = Some((session_id, count));
        Ok(())
    }

    fn refresh_selected_online_state(&mut self) {
        let online = self.lifecycle == LinkAudioLifecycle::Enabled
            && self
                .selected_subscriber
                .is_some_and(|id| self.remote_channels.contains_key(&id));
        if online && !self.subscriber_online {
            if self.subscriber_was_connected {
                self.telemetry
                    .inner
                    .reconnects
                    .fetch_add(1, Ordering::Relaxed);
            }
            self.subscriber_was_connected = true;
        }
        self.subscriber_online = online;
    }

    fn ensure_not_stopped(&self) -> Result<(), LinkAudioError> {
        if self.lifecycle == LinkAudioLifecycle::Stopped {
            Err(LinkAudioError::Stopped)
        } else {
            Ok(())
        }
    }

    fn ensure_enabled(&self) -> Result<(), LinkAudioError> {
        match self.lifecycle {
            LinkAudioLifecycle::Enabled => Ok(()),
            LinkAudioLifecycle::Disabled => Err(LinkAudioError::Disabled),
            LinkAudioLifecycle::Stopped => Err(LinkAudioError::Stopped),
        }
    }
}

fn upsert_channel(
    catalog: &mut BTreeMap<LinkAudioChannelId, LinkAudioChannel>,
    channel: LinkAudioChannel,
) -> ChannelCatalogChange {
    match catalog.get(&channel.id) {
        None => {
            catalog.insert(channel.id, channel);
            ChannelCatalogChange::Discovered
        }
        Some(previous) if previous == &channel => ChannelCatalogChange::Unchanged,
        Some(_) => {
            catalog.insert(channel.id, channel);
            ChannelCatalogChange::Renamed
        }
    }
}

fn placeholder_metadata() -> LinkAudioBufferMetadata {
    LinkAudioBufferMetadata {
        channel_id: LinkAudioChannelId::default(),
        format: LinkAudioFormat {
            frames: 1,
            channels: 1,
            sample_rate_hz: 1,
        },
        count: 0,
        session_id: LinkAudioSessionId::default(),
        session_beat_time: 0.0,
        tempo: 120.0,
        beat_mapping: LinkAudioBeatMapping::ForeignSession,
        mapping_capture: None,
    }
}

/// Provider-side configuration, lifecycle, selection, or buffer failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkAudioError {
    /// A display name violated its finite C-string contract.
    InvalidName(&'static str),
    /// A buffer format or sample length was invalid.
    InvalidFormat(&'static str),
    /// A queue bound was zero.
    InvalidQueue(&'static str),
    /// The audited native Link Audio binding rejected an operation.
    Native(String),
    /// The fixed packet pool had no available slot.
    QueueFull,
    /// The packet exceeded its preallocated sample storage.
    BufferTooLarge {
        /// Actual signed sample count.
        samples: usize,
        /// Configured maximum signed sample count.
        max_samples: usize,
    },
    /// Link Audio is currently disabled.
    Disabled,
    /// The shared provider lifecycle has ended.
    Stopped,
    /// A publisher ID was not announced by this provider.
    UnknownPublisher(LinkAudioChannelId),
    /// A subscriber ID was not present in the discovered catalog.
    UnknownRemoteChannel(LinkAudioChannelId),
    /// No publisher was explicitly selected.
    NoPublisherSelected,
    /// No subscriber was explicitly selected.
    NoSubscriberSelected,
    /// The selected subscriber is temporarily absent.
    SubscriberOffline(LinkAudioChannelId),
    /// A render capture is already outstanding.
    CaptureInProgress,
    /// Render commit occurred without a matching capture.
    NoActiveCapture,
    /// Selection or capture state changed before commit.
    StaleCapture,
    /// Buffer timing was nonfinite or reversed.
    InvalidTimestamp,
    /// A callback delivered a channel other than the selected persistent ID.
    TargetMismatch {
        /// Explicitly selected channel.
        selected: LinkAudioChannelId,
        /// Channel carried by the callback.
        received: LinkAudioChannelId,
    },
    /// A remote count repeated or moved backward.
    OutOfOrder {
        /// Last accepted count.
        previous: u64,
        /// Rejected count.
        received: u64,
    },
}

impl fmt::Display for LinkAudioError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidName(reason)
            | Self::InvalidFormat(reason)
            | Self::InvalidQueue(reason) => formatter.write_str(reason),
            Self::Native(reason) => write!(formatter, "native Link Audio error: {reason}"),
            Self::QueueFull => formatter.write_str("Link Audio fixed queue is full"),
            Self::BufferTooLarge {
                samples,
                max_samples,
            } => write!(
                formatter,
                "Link Audio buffer has {samples} samples, maximum is {max_samples}"
            ),
            Self::Disabled => formatter.write_str("Link Audio is disabled"),
            Self::Stopped => formatter.write_str("Link Audio provider has stopped"),
            Self::UnknownPublisher(id) => write!(formatter, "unknown publisher ID {id}"),
            Self::UnknownRemoteChannel(id) => write!(formatter, "unknown remote channel ID {id}"),
            Self::NoPublisherSelected => formatter.write_str("no Link Audio publisher selected"),
            Self::NoSubscriberSelected => formatter.write_str("no Link Audio subscriber selected"),
            Self::SubscriberOffline(id) => {
                write!(formatter, "selected Link Audio channel {id} is offline")
            }
            Self::CaptureInProgress => {
                formatter.write_str("a Link Audio render capture is already active")
            }
            Self::NoActiveCapture => formatter.write_str("no Link Audio render capture is active"),
            Self::StaleCapture => {
                formatter.write_str("Link Audio selection changed before render commit")
            }
            Self::InvalidTimestamp => formatter.write_str("invalid Link Audio beat timestamp"),
            Self::TargetMismatch { selected, received } => write!(
                formatter,
                "received channel {received} while {selected} is selected"
            ),
            Self::OutOfOrder { previous, received } => write!(
                formatter,
                "remote buffer count {received} does not follow {previous}"
            ),
        }
    }
}

impl std::error::Error for LinkAudioError {}

impl From<rusty_link::AudioError> for LinkAudioError {
    fn from(value: rusty_link::AudioError) -> Self {
        Self::Native(value.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PEER_A: LinkAudioPeerId = LinkAudioPeerId::from_bytes(*b"peer-a01");
    const PEER_B: LinkAudioPeerId = LinkAudioPeerId::from_bytes(*b"peer-b01");
    const LOCAL_CHANNEL: LinkAudioChannelId = LinkAudioChannelId::from_bytes(*b"local-01");
    const REMOTE_CHANNEL: LinkAudioChannelId = LinkAudioChannelId::from_bytes(*b"remote01");
    const OTHER_CHANNEL: LinkAudioChannelId = LinkAudioChannelId::from_bytes(*b"remote02");
    const SESSION_A: LinkAudioSessionId = LinkAudioSessionId::from_bytes(*b"session1");
    const SESSION_B: LinkAudioSessionId = LinkAudioSessionId::from_bytes(*b"session2");

    fn name(value: &str) -> LinkAudioName {
        LinkAudioName::new(value).unwrap()
    }

    fn local_peer() -> LinkAudioPeer {
        LinkAudioPeer {
            id: PEER_A,
            name: name("Neume"),
        }
    }

    fn remote(id: LinkAudioChannelId, channel_name: &str) -> LinkAudioChannel {
        LinkAudioChannel {
            id,
            name: name(channel_name),
            peer_id: PEER_B,
            peer_name: name("Remote app"),
        }
    }

    fn format() -> LinkAudioFormat {
        LinkAudioFormat {
            frames: 4,
            channels: 2,
            sample_rate_hz: 48_000,
        }
    }

    fn metadata(
        channel_id: LinkAudioChannelId,
        session_id: LinkAudioSessionId,
        count: u64,
    ) -> LinkAudioBufferMetadata {
        LinkAudioBufferMetadata {
            channel_id,
            format: format(),
            count,
            session_id,
            session_beat_time: 32.0,
            tempo: 120.0,
            beat_mapping: LinkAudioBeatMapping::Mapped {
                begin_beat: 8.0,
                end_beat: 8.000_166_666_667,
            },
            mapping_capture: Some(LinkAudioMappingCapture {
                host_time_micros: 2_000_000,
                quantum: 4.0,
            }),
        }
    }

    #[test]
    fn persistent_ids_survive_mutable_human_names() {
        let mut provider = SimulatedLinkAudioProvider::new(local_peer(), 2, 16).unwrap();
        provider
            .upsert_publisher(LOCAL_CHANNEL, name("Master"))
            .unwrap();
        provider.set_peer_name(&name("Renamed Neume")).unwrap();
        assert_eq!(provider.local_peer().id, PEER_A);
        assert_eq!(provider.local_peer().name.as_str(), "Renamed Neume");
        assert_eq!(
            provider
                .upsert_publisher(LOCAL_CHANNEL, name("Main output"))
                .unwrap(),
            ChannelCatalogChange::Renamed
        );
        assert_eq!(provider.publishers().count(), 1);
    }

    #[test]
    fn lifecycle_and_selection_are_explicit_and_terminal_stop_is_final() {
        let mut provider = SimulatedLinkAudioProvider::new(local_peer(), 2, 16).unwrap();
        provider
            .upsert_publisher(LOCAL_CHANNEL, name("Master"))
            .unwrap();
        provider
            .upsert_remote_channel(remote(REMOTE_CHANNEL, "Return"))
            .unwrap();
        provider.select_publisher(Some(LOCAL_CHANNEL)).unwrap();
        provider.select_subscriber(Some(REMOTE_CHANNEL)).unwrap();
        assert!(!provider.subscriber_online());
        provider.enable().unwrap();
        assert!(provider.subscriber_online());
        provider.disable().unwrap();
        assert_eq!(provider.selected_subscriber(), Some(REMOTE_CHANNEL));
        provider.stop();
        assert_eq!(provider.lifecycle(), LinkAudioLifecycle::Stopped);
        assert!(matches!(provider.enable(), Err(LinkAudioError::Stopped)));
    }

    #[test]
    fn fixed_queue_preserves_signed_interleaving_and_reports_overflow() {
        let telemetry = LinkAudioTelemetry::default();
        let queue =
            BoundedLinkAudioQueue::new(LinkAudioQueueDirection::Incoming, 1, 8, telemetry.clone())
                .unwrap();
        let samples = [i16::MIN, -12, 0, 12, 300, -300, i16::MAX, 1];
        queue
            .try_enqueue(metadata(REMOTE_CHANNEL, SESSION_A, 0), &samples)
            .unwrap();
        assert!(matches!(
            queue.try_enqueue(metadata(REMOTE_CHANNEL, SESSION_A, 1), &samples),
            Err(LinkAudioError::QueueFull)
        ));
        {
            let lease = queue.try_dequeue().unwrap();
            assert_eq!(lease.samples(), samples);
            assert_eq!(lease.metadata().format.channels, 2);
        }
        queue
            .try_enqueue(metadata(REMOTE_CHANNEL, SESSION_A, 1), &samples)
            .unwrap();
        assert_eq!(telemetry.snapshot().overflow_buffers, 1);
    }

    #[test]
    fn one_capture_drives_render_timestamps_and_blocks_target_changes() {
        let mut provider = SimulatedLinkAudioProvider::new(local_peer(), 2, 16).unwrap();
        provider
            .upsert_publisher(LOCAL_CHANNEL, name("Master"))
            .unwrap();
        provider.select_publisher(Some(LOCAL_CHANNEL)).unwrap();
        provider.enable().unwrap();
        let capture = provider
            .begin_render(SESSION_A, 1_000_000, 16.0, 120.0, 4.0)
            .unwrap();
        assert!(matches!(
            provider.select_publisher(None),
            Err(LinkAudioError::CaptureInProgress)
        ));
        provider.commit_render(capture, format(), &[1; 8]).unwrap();
        let packet = provider.try_take_rendered().unwrap();
        assert_eq!(packet.metadata().session_id, SESSION_A);
        assert!((packet.metadata().session_beat_time - 16.0).abs() < f64::EPSILON);
        assert_eq!(
            packet.metadata().mapping_capture,
            Some(LinkAudioMappingCapture {
                host_time_micros: 1_000_000,
                quantum: 4.0,
            })
        );
        let LinkAudioBeatMapping::Mapped {
            begin_beat,
            end_beat,
        } = packet.metadata().beat_mapping
        else {
            panic!("rendered packet must carry a local mapping");
        };
        assert!((begin_beat - 16.0).abs() < f64::EPSILON);
        assert!((end_beat - 16.000_166_666_667).abs() < 1.0e-12);
        assert_eq!(provider.telemetry().snapshot().rejected_target_changes, 1);
    }

    #[test]
    fn begin_and_end_mapping_dropout_and_session_reconnect_are_visible() {
        let mut provider = SimulatedLinkAudioProvider::new(local_peer(), 4, 16).unwrap();
        provider
            .upsert_remote_channel(remote(REMOTE_CHANNEL, "Return"))
            .unwrap();
        provider.select_subscriber(Some(REMOTE_CHANNEL)).unwrap();
        provider.enable().unwrap();
        provider
            .receive_callback(
                metadata(REMOTE_CHANNEL, SESSION_A, 4),
                &[0, 1, 2, 3, 4, 5, 6, 7],
            )
            .unwrap();
        provider
            .receive_callback(
                metadata(REMOTE_CHANNEL, SESSION_A, 7),
                &[0, 1, 2, 3, 4, 5, 6, 7],
            )
            .unwrap();
        provider
            .receive_callback(
                metadata(REMOTE_CHANNEL, SESSION_B, 0),
                &[0, 1, 2, 3, 4, 5, 6, 7],
            )
            .unwrap();
        let snapshot = provider.telemetry().snapshot();
        assert_eq!(snapshot.dropout_events, 1);
        assert_eq!(snapshot.dropped_remote_buffers, 2);
        assert_eq!(snapshot.reconnects, 1);
        let packet = provider.try_receive().unwrap();
        assert!(matches!(
            packet.metadata().beat_mapping,
            LinkAudioBeatMapping::Mapped { .. }
        ));
    }

    #[test]
    fn reconnect_keeps_the_selected_id_and_never_follows_a_matching_name() {
        let mut provider = SimulatedLinkAudioProvider::new(local_peer(), 2, 16).unwrap();
        provider
            .upsert_remote_channel(remote(REMOTE_CHANNEL, "Return"))
            .unwrap();
        provider.select_subscriber(Some(REMOTE_CHANNEL)).unwrap();
        provider.enable().unwrap();
        provider.remove_remote_channel(REMOTE_CHANNEL).unwrap();
        provider
            .upsert_remote_channel(remote(OTHER_CHANNEL, "Return"))
            .unwrap();
        assert_eq!(provider.selected_subscriber(), Some(REMOTE_CHANNEL));
        assert!(!provider.subscriber_online());
        provider
            .upsert_remote_channel(remote(REMOTE_CHANNEL, "Renamed return"))
            .unwrap();
        assert!(provider.subscriber_online());
        let snapshot = provider.telemetry().snapshot();
        assert_eq!(snapshot.disconnects, 1);
        assert_eq!(snapshot.reconnects, 1);
    }

    #[test]
    fn wrong_callback_target_and_out_of_order_counts_are_rejected() {
        let mut provider = SimulatedLinkAudioProvider::new(local_peer(), 2, 16).unwrap();
        provider
            .upsert_remote_channel(remote(REMOTE_CHANNEL, "Return"))
            .unwrap();
        provider.select_subscriber(Some(REMOTE_CHANNEL)).unwrap();
        provider.enable().unwrap();
        assert!(matches!(
            provider.receive_callback(metadata(OTHER_CHANNEL, SESSION_A, 0), &[0; 8]),
            Err(LinkAudioError::TargetMismatch { .. })
        ));
        provider
            .receive_callback(metadata(REMOTE_CHANNEL, SESSION_A, 3), &[0; 8])
            .unwrap();
        assert!(matches!(
            provider.receive_callback(metadata(REMOTE_CHANNEL, SESSION_A, 3), &[0; 8]),
            Err(LinkAudioError::OutOfOrder { .. })
        ));
        let snapshot = provider.telemetry().snapshot();
        assert_eq!(snapshot.rejected_target_changes, 1);
        assert_eq!(snapshot.out_of_order_buffers, 1);
    }

    #[test]
    fn adaptation_reuses_neume_rt_clock_domain_primitive() {
        let config = format()
            .adaptation_config(44_100, AsyncBridgeTuning::default())
            .unwrap();
        assert_eq!(config.channels, 2);
        assert_eq!(config.input_rate_hz, 48_000);
        assert_eq!(config.output_rate_hz, 44_100);
    }

    #[test]
    fn native_status_and_mit_boundary_are_explicit() {
        let availability = native_link_audio_availability();
        assert!(availability.available);
        assert_eq!(availability.binding_version, "0.4.9+neume-link-audio.1");
        assert_eq!(availability.reason, None);
        assert!(LINK_AUDIO_NATIVE_PROVENANCE.contains("LinkAudioSink::id"));

        let root_manifest = include_str!("../../../Cargo.toml");
        let root_lock = include_str!("../../../Cargo.lock");
        assert!(root_manifest.contains("license      = \"MIT\""));
        assert!(!root_manifest.contains("rusty_link"));
        assert!(!root_lock.contains("rusty_link"));
        let provider_manifest = include_str!("../Cargo.toml");
        assert!(provider_manifest.contains("license = \"GPL-2.0-or-later\""));
        assert!(provider_manifest.contains("path = \"vendor/rusty-link\""));
    }
}
