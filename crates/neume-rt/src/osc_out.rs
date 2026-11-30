//! Bounded OSC input and real-time OSC output via `rosc` + UDP.
//!
//! [`OscSink`] owns a UDP socket bound to an ephemeral local port and
//! pointed at one remote address. Audio threads push [`OscMessage`]
//! values into a lock-free bounded channel; a dedicated OSC sender
//! thread drains the channel, serialises each message into an OSC
//! packet, and writes it to the socket. Encoding and the blocking
//! `send_to` syscall run on the sender thread, never on the caller.
//!
//! [`OscInput`] owns a separate receive worker. The worker authorizes the
//! source, decodes messages and bundles, enforces fixed packet/source/rate
//! limits, and posts decoded messages to one bounded channel. No socket,
//! decoder, rate limiter, or heap-backed OSC value enters an audio callback.

use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use rosc::{OscMessage, OscPacket, OscTime};

const OSC_IMMEDIATE: OscTime = OscTime {
    seconds: 0,
    fractional: 1,
};
const MAX_OSC_PACKETS_PER_DATAGRAM: usize = 4096;
const MAX_OSC_BUNDLE_DEPTH: usize = 32;
const MAX_OSC_INPUT_QUEUE: usize = 65_536;
const MAX_OSC_SOURCES: usize = 4096;
const MAX_OSC_DATAGRAMS_PER_SOURCE_PER_SECOND: usize = 10_000;
const MAX_OSC_MESSAGES_PER_SOURCE_PER_SECOND: usize = 100_000;

/// Structural limits applied before one untrusted UDP datagram is decoded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OscDecodeLimits {
    /// Largest datagram accepted by the receive worker.
    pub max_datagram_bytes: usize,
    /// Largest number of message and bundle packets in one datagram.
    pub max_packets_per_datagram: usize,
    /// Deepest accepted nested bundle.
    pub max_bundle_depth: usize,
}

impl Default for OscDecodeLimits {
    fn default() -> Self {
        Self {
            max_datagram_bytes: 16 * 1024,
            max_packets_per_datagram: 256,
            max_bundle_depth: 8,
        }
    }
}

/// Fixed ingress limits for [`OscInput`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OscInputLimits {
    /// Datagram decode limits.
    pub decode: OscDecodeLimits,
    /// Capacity of the worker-to-consumer decoded-message channel.
    pub queue_capacity: usize,
    /// Maximum distinct source IPs retained by the rate limiter.
    pub max_sources: usize,
    /// Maximum datagrams admitted from one source IP per second before decode.
    pub datagrams_per_source_per_second: usize,
    /// Maximum decoded messages accepted from one source IP per second.
    pub messages_per_source_per_second: usize,
}

impl Default for OscInputLimits {
    fn default() -> Self {
        Self {
            decode: OscDecodeLimits::default(),
            queue_capacity: 256,
            max_sources: 64,
            datagrams_per_source_per_second: 256,
            messages_per_source_per_second: 512,
        }
    }
}

/// Network authorization for OSC input.
///
/// Loopback is the default. Listening on a non-loopback or wildcard address
/// requires the explicit allow-list variant, and datagrams from non-loopback
/// sources are then accepted only when their exact IP is listed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum OscInputAuthorization {
    /// Bind only to a loopback address and accept only loopback sources.
    #[default]
    LoopbackOnly,
    /// Permit a non-loopback bind and accept the listed non-loopback sources.
    ExplicitIpAllowList(Vec<IpAddr>),
}

impl OscInputAuthorization {
    /// Construct an explicit non-loopback authorization policy.
    ///
    /// # Errors
    ///
    /// Returns [`OscInputOpenError::InvalidConfiguration`] when the allow
    /// list is empty, contains an unspecified address, or contains duplicates.
    pub fn explicit_ip_allow_list<I>(sources: I) -> Result<Self, OscInputOpenError>
    where
        I: IntoIterator<Item = IpAddr>,
    {
        let mut sources = sources.into_iter().collect::<Vec<_>>();
        sources.sort_unstable();
        if sources.is_empty() || sources.iter().any(IpAddr::is_unspecified) {
            return Err(OscInputOpenError::InvalidConfiguration(
                "the explicit OSC source allow list must contain concrete IP addresses",
            ));
        }
        let before = sources.len();
        sources.dedup();
        if sources.len() != before {
            return Err(OscInputOpenError::InvalidConfiguration(
                "the explicit OSC source allow list contains duplicates",
            ));
        }
        Ok(Self::ExplicitIpAllowList(sources))
    }

    fn permits_bind(&self, address: IpAddr) -> bool {
        address.is_loopback() || matches!(self, Self::ExplicitIpAllowList(_))
    }

    fn permits_source(&self, address: IpAddr) -> bool {
        if address.is_loopback() {
            return true;
        }
        matches!(self, Self::ExplicitIpAllowList(sources) if sources.binary_search(&address).is_ok())
    }
}

/// Configuration for one bounded OSC UDP receive worker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OscInputConfig {
    /// Local UDP address. The default is an ephemeral IPv4 loopback port.
    pub bind: SocketAddr,
    /// Authorization required for the bind address and every source.
    pub authorization: OscInputAuthorization,
    /// Fixed decode, queue, source-table, and rate limits.
    pub limits: OscInputLimits,
}

impl Default for OscInputConfig {
    fn default() -> Self {
        Self {
            bind: SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0),
            authorization: OscInputAuthorization::default(),
            limits: OscInputLimits::default(),
        }
    }
}

/// One decoded OSC message with its UDP source and effective bundle timetag.
#[derive(Clone, Debug, PartialEq)]
pub struct OscIngressMessage {
    /// Source socket that sent the datagram.
    pub source: SocketAddr,
    /// Effective enclosing-bundle timetag, or `None` for an immediate message.
    pub timetag: Option<OscTime>,
    /// Decoded OSC message.
    pub message: OscMessage,
}

/// One decoded message before a receive worker attaches network provenance.
#[derive(Clone, Debug, PartialEq)]
pub struct DecodedOscMessage {
    /// Effective enclosing-bundle timetag, or `None` for an immediate message.
    pub timetag: Option<OscTime>,
    /// Decoded OSC message.
    pub message: OscMessage,
}

/// Why one OSC datagram was rejected before admission.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum OscDatagramError {
    /// Caller-supplied decode limits were zero or exceeded hard ceilings.
    #[error("invalid OSC decode limits: {0}")]
    InvalidLimits(&'static str),
    /// Datagram exceeded its configured byte limit.
    #[error("OSC datagram has {actual} bytes, exceeding limit {maximum}")]
    TooLarge {
        /// Actual datagram length.
        actual: usize,
        /// Configured maximum.
        maximum: usize,
    },
    /// Bundle nesting exceeded its configured depth.
    #[error("OSC bundle depth exceeds limit {0}")]
    BundleTooDeep(usize),
    /// Packet count exceeded its configured bound.
    #[error("OSC datagram packet count exceeds limit {0}")]
    TooManyPackets(usize),
    /// Bundle framing was truncated or inconsistent.
    #[error("invalid OSC bundle framing: {0}")]
    InvalidBundle(&'static str),
    /// A nested bundle attempted to precede its enclosing bundle.
    #[error("nested OSC bundle timetag precedes its enclosing bundle")]
    ReversedNestedTimetag,
    /// The datagram did not contain exactly one valid OSC packet.
    #[error("OSC decode failed: {0}")]
    Decode(String),
    /// Bytes remained after the decoded UDP packet.
    #[error("OSC datagram contains trailing bytes")]
    TrailingBytes,
}

/// Decode one bounded OSC UDP datagram and flatten its bundles in wire order.
///
/// This function allocates only on the calling thread and is intended for the
/// OSC receive worker and fuzz harness. It never runs on an audio callback.
///
/// # Errors
///
/// Returns [`OscDatagramError`] when framing, nesting, packet count, timetag
/// order, or the OSC payload violates the supplied limits.
pub fn decode_osc_datagram(
    bytes: &[u8],
    limits: OscDecodeLimits,
) -> Result<Vec<DecodedOscMessage>, OscDatagramError> {
    validate_decode_limits(limits)?;
    if bytes.len() > limits.max_datagram_bytes {
        return Err(OscDatagramError::TooLarge {
            actual: bytes.len(),
            maximum: limits.max_datagram_bytes,
        });
    }
    preflight_packet_shape(bytes, limits)?;
    let (remaining, packet) = rosc::decoder::decode_udp(bytes)
        .map_err(|error| OscDatagramError::Decode(error.to_string()))?;
    if !remaining.is_empty() {
        return Err(OscDatagramError::TrailingBytes);
    }
    flatten_packet(packet, limits.max_packets_per_datagram)
}

fn validate_decode_limits(limits: OscDecodeLimits) -> Result<(), OscDatagramError> {
    if limits.max_datagram_bytes == 0
        || limits.max_datagram_bytes > 65_507
        || limits.max_packets_per_datagram == 0
        || limits.max_packets_per_datagram > MAX_OSC_PACKETS_PER_DATAGRAM
        || limits.max_bundle_depth == 0
        || limits.max_bundle_depth > MAX_OSC_BUNDLE_DEPTH
    {
        return Err(OscDatagramError::InvalidLimits(
            "byte, packet, and depth limits must be nonzero and below hard ceilings",
        ));
    }
    Ok(())
}

fn preflight_packet_shape(bytes: &[u8], limits: OscDecodeLimits) -> Result<(), OscDatagramError> {
    let mut pending = Vec::with_capacity(limits.max_packets_per_datagram.min(32));
    pending.push((bytes, 0usize));
    let mut packets = 0usize;
    while let Some((packet, depth)) = pending.pop() {
        packets += 1;
        if packets > limits.max_packets_per_datagram {
            return Err(OscDatagramError::TooManyPackets(
                limits.max_packets_per_datagram,
            ));
        }
        if !packet.starts_with(b"#bundle\0") {
            continue;
        }
        let nested_depth = depth + 1;
        if nested_depth > limits.max_bundle_depth {
            return Err(OscDatagramError::BundleTooDeep(limits.max_bundle_depth));
        }
        if packet.len() < 16 {
            return Err(OscDatagramError::InvalidBundle("missing timetag"));
        }
        let mut cursor = 16usize;
        while cursor < packet.len() {
            let size_end = cursor
                .checked_add(4)
                .ok_or(OscDatagramError::InvalidBundle("element size overflow"))?;
            let size_bytes = packet
                .get(cursor..size_end)
                .ok_or(OscDatagramError::InvalidBundle("missing element size"))?;
            let size = u32::from_be_bytes(
                size_bytes
                    .try_into()
                    .map_err(|_| OscDatagramError::InvalidBundle("invalid element size"))?,
            ) as usize;
            if size == 0 {
                return Err(OscDatagramError::InvalidBundle("empty element"));
            }
            let element_end = size_end
                .checked_add(size)
                .ok_or(OscDatagramError::InvalidBundle("element length overflow"))?;
            let element = packet
                .get(size_end..element_end)
                .ok_or(OscDatagramError::InvalidBundle("truncated element"))?;
            if pending.len() >= limits.max_packets_per_datagram {
                return Err(OscDatagramError::TooManyPackets(
                    limits.max_packets_per_datagram,
                ));
            }
            pending.push((element, nested_depth));
            cursor = element_end;
        }
    }
    Ok(())
}

fn flatten_packet(
    packet: OscPacket,
    max_packets: usize,
) -> Result<Vec<DecodedOscMessage>, OscDatagramError> {
    let mut pending = Vec::with_capacity(max_packets.min(32));
    pending.push((packet, None));
    let mut messages = Vec::with_capacity(max_packets.min(32));
    while let Some((packet, enclosing_timetag)) = pending.pop() {
        match packet {
            OscPacket::Message(message) => messages.push(DecodedOscMessage {
                timetag: enclosing_timetag,
                message,
            }),
            OscPacket::Bundle(bundle) => {
                let effective = effective_timetag(enclosing_timetag, bundle.timetag)?;
                for child in bundle.content.into_iter().rev() {
                    pending.push((child, effective));
                }
            }
        }
    }
    Ok(messages)
}

fn effective_timetag(
    enclosing: Option<OscTime>,
    nested: OscTime,
) -> Result<Option<OscTime>, OscDatagramError> {
    if nested == OSC_IMMEDIATE {
        return Ok(enclosing);
    }
    if enclosing.is_some_and(|outer| nested < outer) {
        return Err(OscDatagramError::ReversedNestedTimetag);
    }
    Ok(Some(nested))
}

/// Failure to configure or open an [`OscInput`].
#[derive(Debug, thiserror::Error)]
pub enum OscInputOpenError {
    /// A fixed limit or authorization value was invalid.
    #[error("invalid OSC input configuration: {0}")]
    InvalidConfiguration(&'static str),
    /// Loopback-only authorization was used for a non-loopback bind.
    #[error("OSC non-loopback bind `{0}` requires an explicit source allow list")]
    UnauthorizedBind(SocketAddr),
    /// Socket configuration failed.
    #[error("OSC input socket: {0}")]
    Io(#[from] std::io::Error),
    /// The dedicated receive worker could not be spawned.
    #[error("could not spawn OSC input worker")]
    Spawn,
}

/// Nonblocking receive outcome from [`OscInput`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum OscInputReceiveError {
    /// No decoded message arrived before the deadline.
    #[error("OSC input receive timed out")]
    Timeout,
    /// The receive worker terminated and disconnected its queue.
    #[error("OSC input worker disconnected")]
    Disconnected,
}

/// Atomic ingress counters sampled off the receive worker.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OscInputSnapshot {
    /// Authorized UDP datagrams admitted by the pre-decode source rate limit.
    pub datagrams_received: u64,
    /// Messages decoded from valid messages and bundles.
    pub messages_decoded: u64,
    /// Datagram decode or structural validation failures.
    pub malformed_datagrams: u64,
    /// Datagram payloads larger than the configured receive bound.
    pub oversized_datagrams: u64,
    /// Datagrams rejected by source authorization.
    pub unauthorized_datagrams: u64,
    /// Authorized datagrams rejected by the pre-decode per-source rate limit.
    pub rate_limited_datagrams: u64,
    /// Messages rejected by the per-source rate limit.
    pub rate_limited_messages: u64,
    /// Messages rejected because the bounded decoded queue was full.
    pub queue_overflow_messages: u64,
    /// Messages rejected because the fixed source table was full.
    pub source_table_overflow_messages: u64,
    /// Datagrams rejected before decode because the fixed source table was full.
    pub source_table_overflow_datagrams: u64,
    /// Number of source IP records currently retained.
    pub tracked_sources: usize,
}

#[derive(Default)]
struct OscInputMetrics {
    datagrams_received: AtomicU64,
    messages_decoded: AtomicU64,
    malformed_datagrams: AtomicU64,
    oversized_datagrams: AtomicU64,
    unauthorized_datagrams: AtomicU64,
    rate_limited_datagrams: AtomicU64,
    rate_limited_messages: AtomicU64,
    queue_overflow_messages: AtomicU64,
    source_table_overflow_messages: AtomicU64,
    source_table_overflow_datagrams: AtomicU64,
    tracked_sources: AtomicUsize,
}

/// Cloneable read handle for receive-worker telemetry.
#[derive(Clone)]
pub struct OscInputMonitor(Arc<OscInputMetrics>);

impl OscInputMonitor {
    /// Sample all monotonic receive counters.
    #[must_use]
    pub fn snapshot(&self) -> OscInputSnapshot {
        OscInputSnapshot {
            datagrams_received: self.0.datagrams_received.load(Ordering::Relaxed),
            messages_decoded: self.0.messages_decoded.load(Ordering::Relaxed),
            malformed_datagrams: self.0.malformed_datagrams.load(Ordering::Relaxed),
            oversized_datagrams: self.0.oversized_datagrams.load(Ordering::Relaxed),
            unauthorized_datagrams: self.0.unauthorized_datagrams.load(Ordering::Relaxed),
            rate_limited_datagrams: self.0.rate_limited_datagrams.load(Ordering::Relaxed),
            rate_limited_messages: self.0.rate_limited_messages.load(Ordering::Relaxed),
            queue_overflow_messages: self.0.queue_overflow_messages.load(Ordering::Relaxed),
            source_table_overflow_messages: self
                .0
                .source_table_overflow_messages
                .load(Ordering::Relaxed),
            source_table_overflow_datagrams: self
                .0
                .source_table_overflow_datagrams
                .load(Ordering::Relaxed),
            tracked_sources: self.0.tracked_sources.load(Ordering::Relaxed),
        }
    }
}

struct SourceRateState {
    address: IpAddr,
    window_started: Instant,
    accepted_datagrams: usize,
    accepted_messages: usize,
}

enum RateDecision {
    Accept,
    RateLimited,
    SourceTableFull,
}

struct SourceRateLimiter {
    states: Vec<SourceRateState>,
    max_sources: usize,
    datagrams_per_second: usize,
    messages_per_second: usize,
}

impl SourceRateLimiter {
    fn new(max_sources: usize, datagrams_per_second: usize, messages_per_second: usize) -> Self {
        Self {
            states: Vec::with_capacity(max_sources),
            max_sources,
            datagrams_per_second,
            messages_per_second,
        }
    }

    fn admit_datagram(&mut self, address: IpAddr, now: Instant) -> RateDecision {
        let max_sources = self.max_sources;
        let datagrams_per_second = self.datagrams_per_second;
        let Some(state) = source_state(&mut self.states, max_sources, address, now) else {
            return RateDecision::SourceTableFull;
        };
        reset_source_window(state, now);
        if state.accepted_datagrams >= datagrams_per_second {
            return RateDecision::RateLimited;
        }
        state.accepted_datagrams += 1;
        RateDecision::Accept
    }

    fn admit_message(&mut self, address: IpAddr, now: Instant) -> RateDecision {
        let max_sources = self.max_sources;
        let messages_per_second = self.messages_per_second;
        let Some(state) = source_state(&mut self.states, max_sources, address, now) else {
            return RateDecision::SourceTableFull;
        };
        reset_source_window(state, now);
        if state.accepted_messages >= messages_per_second {
            return RateDecision::RateLimited;
        }
        state.accepted_messages += 1;
        RateDecision::Accept
    }
}

fn source_state(
    states: &mut Vec<SourceRateState>,
    max_sources: usize,
    address: IpAddr,
    now: Instant,
) -> Option<&mut SourceRateState> {
    if let Some(index) = states.iter().position(|state| state.address == address) {
        return states.get_mut(index);
    }
    if states.len() >= max_sources {
        return None;
    }
    states.push(SourceRateState {
        address,
        window_started: now,
        accepted_datagrams: 0,
        accepted_messages: 0,
    });
    states.last_mut()
}

fn reset_source_window(state: &mut SourceRateState, now: Instant) {
    if now.duration_since(state.window_started) >= Duration::from_secs(1) {
        state.window_started = now;
        state.accepted_datagrams = 0;
        state.accepted_messages = 0;
    }
}

/// Bounded OSC UDP receive worker.
pub struct OscInput {
    receiver: crossbeam_channel::Receiver<OscIngressMessage>,
    local: SocketAddr,
    monitor: OscInputMonitor,
    shutdown: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl OscInput {
    /// Bind and start one receive worker.
    ///
    /// # Errors
    ///
    /// Returns [`OscInputOpenError`] for invalid fixed limits, unauthorized
    /// non-loopback binding, socket failures, or thread spawn failure.
    pub fn open(config: OscInputConfig) -> Result<Self, OscInputOpenError> {
        validate_input_config(&config)?;
        if !config.authorization.permits_bind(config.bind.ip()) {
            return Err(OscInputOpenError::UnauthorizedBind(config.bind));
        }
        let socket = UdpSocket::bind(config.bind)?;
        socket.set_read_timeout(Some(Duration::from_millis(20)))?;
        let local = socket.local_addr()?;
        let (sender, receiver) = crossbeam_channel::bounded(config.limits.queue_capacity);
        let shutdown = Arc::new(AtomicBool::new(false));
        let worker_shutdown = Arc::clone(&shutdown);
        let metrics = Arc::new(OscInputMetrics::default());
        let worker_metrics = Arc::clone(&metrics);
        let authorization = config.authorization;
        let limits = config.limits;
        let join = std::thread::Builder::new()
            .name("neume-osc-rx".to_owned())
            .spawn(move || {
                // Winsock reports an error for truncated UDP packets. Receive the
                // entire datagram so the worker keeps its source and can reject it
                // against the configured limit before decoding.
                let mut buffer = vec![0u8; usize::from(u16::MAX)];
                let mut rate_limiter = SourceRateLimiter::new(
                    limits.max_sources,
                    limits.datagrams_per_source_per_second,
                    limits.messages_per_source_per_second,
                );
                while !worker_shutdown.load(Ordering::Acquire) {
                    let (length, source) = match socket.recv_from(&mut buffer) {
                        Ok(datagram) => datagram,
                        Err(error)
                            if matches!(
                                error.kind(),
                                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                            ) =>
                        {
                            continue;
                        }
                        Err(_) => break,
                    };
                    if !authorization.permits_source(source.ip()) {
                        worker_metrics
                            .unauthorized_datagrams
                            .fetch_add(1, Ordering::Relaxed);
                        continue;
                    }
                    match rate_limiter.admit_datagram(source.ip(), Instant::now()) {
                        RateDecision::Accept => worker_metrics
                            .tracked_sources
                            .store(rate_limiter.states.len(), Ordering::Relaxed),
                        RateDecision::RateLimited => {
                            worker_metrics
                                .rate_limited_datagrams
                                .fetch_add(1, Ordering::Relaxed);
                            continue;
                        }
                        RateDecision::SourceTableFull => {
                            worker_metrics
                                .source_table_overflow_datagrams
                                .fetch_add(1, Ordering::Relaxed);
                            continue;
                        }
                    }
                    worker_metrics
                        .datagrams_received
                        .fetch_add(1, Ordering::Relaxed);
                    if length > limits.decode.max_datagram_bytes {
                        worker_metrics
                            .oversized_datagrams
                            .fetch_add(1, Ordering::Relaxed);
                        continue;
                    }
                    let Ok(decoded) = decode_osc_datagram(&buffer[..length], limits.decode) else {
                        worker_metrics
                            .malformed_datagrams
                            .fetch_add(1, Ordering::Relaxed);
                        continue;
                    };
                    for decoded in decoded {
                        worker_metrics
                            .messages_decoded
                            .fetch_add(1, Ordering::Relaxed);
                        match rate_limiter.admit_message(source.ip(), Instant::now()) {
                            RateDecision::Accept => {
                                worker_metrics
                                    .tracked_sources
                                    .store(rate_limiter.states.len(), Ordering::Relaxed);
                            }
                            RateDecision::RateLimited => {
                                worker_metrics
                                    .rate_limited_messages
                                    .fetch_add(1, Ordering::Relaxed);
                                continue;
                            }
                            RateDecision::SourceTableFull => {
                                worker_metrics
                                    .source_table_overflow_messages
                                    .fetch_add(1, Ordering::Relaxed);
                                continue;
                            }
                        }
                        if sender
                            .try_send(OscIngressMessage {
                                source,
                                timetag: decoded.timetag,
                                message: decoded.message,
                            })
                            .is_err()
                        {
                            worker_metrics
                                .queue_overflow_messages
                                .fetch_add(1, Ordering::Relaxed);
                        }
                    }
                }
            })
            .map_err(|_| OscInputOpenError::Spawn)?;
        Ok(Self {
            receiver,
            local,
            monitor: OscInputMonitor(metrics),
            shutdown,
            join: Some(join),
        })
    }

    /// Local socket address selected by the operating system.
    #[must_use]
    pub const fn local_addr(&self) -> SocketAddr {
        self.local
    }

    /// Clone a read-only telemetry handle that can outlive this owner.
    #[must_use]
    pub fn monitor(&self) -> OscInputMonitor {
        self.monitor.clone()
    }

    /// Try to receive one decoded message without blocking.
    #[must_use]
    pub fn try_recv(&self) -> Option<OscIngressMessage> {
        self.receiver.try_recv().ok()
    }

    /// Wait up to `timeout` for one decoded message on a non-audio worker.
    ///
    /// # Errors
    ///
    /// Returns [`OscInputReceiveError::Timeout`] at the deadline or
    /// [`OscInputReceiveError::Disconnected`] after worker termination.
    pub fn recv_timeout(
        &self,
        timeout: Duration,
    ) -> Result<OscIngressMessage, OscInputReceiveError> {
        self.receiver
            .recv_timeout(timeout)
            .map_err(|error| match error {
                crossbeam_channel::RecvTimeoutError::Timeout => OscInputReceiveError::Timeout,
                crossbeam_channel::RecvTimeoutError::Disconnected => {
                    OscInputReceiveError::Disconnected
                }
            })
    }
}

fn validate_input_config(config: &OscInputConfig) -> Result<(), OscInputOpenError> {
    let limits = config.limits;
    if limits.decode.max_datagram_bytes == 0 || limits.decode.max_datagram_bytes > 65_507 {
        return Err(OscInputOpenError::InvalidConfiguration(
            "OSC datagram byte limit must be in 1..=65507",
        ));
    }
    if limits.decode.max_packets_per_datagram == 0
        || limits.decode.max_bundle_depth == 0
        || limits.queue_capacity == 0
        || limits.max_sources == 0
        || limits.datagrams_per_source_per_second == 0
        || limits.messages_per_source_per_second == 0
    {
        return Err(OscInputOpenError::InvalidConfiguration(
            "OSC packet, depth, queue, source, and rate limits must be nonzero",
        ));
    }
    if limits.decode.max_packets_per_datagram > MAX_OSC_PACKETS_PER_DATAGRAM
        || limits.decode.max_bundle_depth > MAX_OSC_BUNDLE_DEPTH
        || limits.queue_capacity > MAX_OSC_INPUT_QUEUE
        || limits.max_sources > MAX_OSC_SOURCES
        || limits.datagrams_per_source_per_second > MAX_OSC_DATAGRAMS_PER_SOURCE_PER_SECOND
        || limits.messages_per_source_per_second > MAX_OSC_MESSAGES_PER_SOURCE_PER_SECOND
    {
        return Err(OscInputOpenError::InvalidConfiguration(
            "OSC structural, queue, source, or rate limit exceeds its hard safety ceiling",
        ));
    }
    if let OscInputAuthorization::ExplicitIpAllowList(sources) = &config.authorization
        && (sources.is_empty()
            || sources.iter().any(IpAddr::is_unspecified)
            || !sources.windows(2).all(|pair| pair[0] < pair[1]))
    {
        return Err(OscInputOpenError::InvalidConfiguration(
            "the explicit OSC source allow list must be nonempty, sorted, unique, and concrete",
        ));
    }
    Ok(())
}

impl Drop for OscInput {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Release);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

/// OSC sink: one outbound UDP socket pointed at one remote, driven by
/// a dedicated sender thread.
pub struct OscSink {
    sender: crossbeam_channel::Sender<OscCommand>,
    /// Local address the sender thread's socket is bound to.
    local: SocketAddr,
    /// Set to `true` to ask the sender thread to exit; joined in
    /// `Drop`.
    shutdown: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

enum OscCommand {
    Owned(OscMessage),
    Float { address: &'static str, value: f32 },
}

/// Failure modes for [`OscSink`].
#[derive(Debug, thiserror::Error)]
pub enum OscError {
    /// Could not bind / connect the UDP socket.
    #[error("OSC socket: {0}")]
    Io(#[from] std::io::Error),
    /// rosc rejected the message during encoding.
    #[error("OSC encode: {0}")]
    Encode(String),
    /// Send buffer full or the sender thread terminated.
    #[error("send buffer is full or receiver dropped")]
    SendFailed,
}

impl OscSink {
    /// Bind a UDP socket on `local` and target `remote`. Use
    /// `0.0.0.0:0` for `local` to pick an ephemeral port.
    pub fn open(local: &str, remote: &str) -> Result<Self, OscError> {
        let socket = UdpSocket::bind(local)?;
        let target: SocketAddr = remote.parse().map_err(|e: std::net::AddrParseError| {
            std::io::Error::new(std::io::ErrorKind::InvalidInput, e.to_string())
        })?;
        let local_addr = socket.local_addr()?;
        Self::spawn(socket, target, local_addr)
    }

    /// Spawn the sender thread around `socket` targeting `target`.
    /// Returns a sink whose `send` posts to the thread.
    fn spawn(socket: UdpSocket, target: SocketAddr, local: SocketAddr) -> Result<Self, OscError> {
        let (tx, rx) = crossbeam_channel::bounded::<OscCommand>(4096);
        let shutdown = Arc::new(AtomicBool::new(false));
        let shutdown_clone = shutdown.clone();
        let join = std::thread::Builder::new()
            .name("neume-osc-tx".to_owned())
            .spawn(move || {
                while !shutdown_clone.load(Ordering::SeqCst) {
                    match rx.recv_timeout(std::time::Duration::from_millis(50)) {
                        Ok(command) => {
                            let message = match command {
                                OscCommand::Owned(message) => message,
                                OscCommand::Float { address, value } => OscMessage {
                                    addr: address.to_owned(),
                                    args: vec![rosc::OscType::Float(value)],
                                },
                            };
                            let packet = rosc::OscPacket::Message(message);
                            if let Ok(buf) = rosc::encoder::encode(&packet) {
                                let _ = socket.send_to(&buf, target);
                            }
                        }
                        Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
                        Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
                    }
                }
            })
            .map_err(|_| OscError::SendFailed)?;
        Ok(Self {
            sender: tx,
            local,
            shutdown,
            join: Some(join),
        })
    }

    /// Enqueue an OSC message for the sender thread. Non-blocking:
    /// returns [`OscError::SendFailed`] if the buffer is full or the
    /// sender thread has terminated. Encoding and the `send_to`
    /// syscall run on the sender thread.
    pub fn send(&self, message: OscMessage) -> Result<(), OscError> {
        self.sender
            .try_send(OscCommand::Owned(message))
            .map_err(|_| OscError::SendFailed)
    }

    /// Convenience: emit `/address f` with a single `f32` argument.
    pub fn send_float(&self, address: &str, value: f32) -> Result<(), OscError> {
        self.send(OscMessage {
            addr: address.to_owned(),
            args: vec![rosc::OscType::Float(value)],
        })
    }

    /// Enqueue a float message whose process-lifetime address was interned
    /// before entering the audio thread. The caller performs no allocation;
    /// the sender thread materializes the owned OSC packet.
    pub fn send_float_interned(&self, address: &'static str, value: f32) -> Result<(), OscError> {
        self.sender
            .try_send(OscCommand::Float { address, value })
            .map_err(|_| OscError::SendFailed)
    }

    /// The local socket address the sender thread is bound to.
    pub fn local_addr(&self) -> std::io::Result<SocketAddr> {
        Ok(self.local)
    }
}

impl Drop for OscSink {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        if let Some(handle) = self.join.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn packet_bytes(packet: &OscPacket) -> Vec<u8> {
        rosc::encoder::encode(packet).expect("test OSC packet encodes")
    }

    fn message(address: &str, value: f32) -> OscPacket {
        OscPacket::Message(OscMessage {
            addr: address.to_owned(),
            args: vec![rosc::OscType::Float(value)],
        })
    }

    fn wait_for_snapshot(
        monitor: &OscInputMonitor,
        predicate: impl Fn(OscInputSnapshot) -> bool,
    ) -> OscInputSnapshot {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            let snapshot = monitor.snapshot();
            if predicate(snapshot) {
                return snapshot;
            }
            assert!(
                Instant::now() < deadline,
                "OSC worker did not settle: {snapshot:?}"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn open_and_local_addr() {
        let sink = OscSink::open("127.0.0.1:0", "127.0.0.1:9000").unwrap();
        let addr = sink.local_addr().unwrap();
        assert_eq!(addr.ip().to_string(), "127.0.0.1");
        assert!(addr.port() > 0);
    }

    #[test]
    fn round_trip_through_loopback() {
        let recv = UdpSocket::bind("127.0.0.1:0").unwrap();
        let recv_addr = recv.local_addr().unwrap();
        recv.set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .unwrap();
        let sink = OscSink::open("127.0.0.1:0", &recv_addr.to_string()).unwrap();
        sink.send_float("/test/value", 0.5).unwrap();
        let mut buf = [0u8; 1024];
        let (n, _) = recv.recv_from(&mut buf).unwrap();
        let pkt = rosc::decoder::decode_udp(&buf[..n]).unwrap();
        let rosc::OscPacket::Message(m) = pkt.1 else {
            panic!("expected message");
        };
        assert_eq!(m.addr, "/test/value");
        match &m.args[0] {
            rosc::OscType::Float(f) => assert!((*f - 0.5).abs() < f32::EPSILON),
            other => panic!("expected float, got {other:?}"),
        }
    }

    #[test]
    fn osc_message_packet_round_trip() {
        // Encode a message via OscPacket, decode it, and verify
        // address + value survive intact (no UDP in the loop).
        let msg = OscMessage {
            addr: "/test".to_owned(),
            args: vec![rosc::OscType::Float(0.5)],
        };
        let packet = rosc::OscPacket::Message(msg);
        let buf = rosc::encoder::encode(&packet).unwrap();
        let decoded = rosc::decoder::decode_udp(&buf).unwrap().1;
        let rosc::OscPacket::Message(m) = decoded else {
            panic!("expected message");
        };
        assert_eq!(m.addr, "/test");
        match &m.args[0] {
            rosc::OscType::Float(f) => assert!((*f - 0.5).abs() < f32::EPSILON),
            other => panic!("expected float, got {other:?}"),
        }
    }

    #[test]
    fn udp_send_to_localhost_delivers_bytes() {
        let recv = UdpSocket::bind("127.0.0.1:0").unwrap();
        let recv_addr = recv.local_addr().unwrap();
        recv.set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .unwrap();
        let sink = OscSink::open("127.0.0.1:0", &recv_addr.to_string()).unwrap();
        let msg = OscMessage {
            addr: "/x".to_owned(),
            args: vec![rosc::OscType::Int(42)],
        };
        sink.send(msg).unwrap();
        let mut buf = [0u8; 1024];
        let (n, _from) = recv.recv_from(&mut buf).unwrap();
        assert!(n > 0);
        let (_rest, pkt) = rosc::decoder::decode_udp(&buf[..n]).unwrap();
        let rosc::OscPacket::Message(m) = pkt else {
            panic!("expected message");
        };
        assert_eq!(m.addr, "/x");
        assert!(matches!(m.args[0], rosc::OscType::Int(42)));
    }

    #[test]
    fn burst_posts_without_blocking_and_delivers() {
        // Posting a back-to-back burst never blocks the caller: each
        // `send` is a non-blocking channel push handed off to the
        // sender thread. Point at a live loopback listener and confirm
        // the sender thread still encodes and delivers the messages.
        let recv = UdpSocket::bind("127.0.0.1:0").unwrap();
        let recv_addr = recv.local_addr().unwrap();
        recv.set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .unwrap();
        let sink = OscSink::open("127.0.0.1:0", &recv_addr.to_string()).unwrap();
        for i in 0..64 {
            sink.send_float("/burst", i as f32).unwrap();
        }
        // Drain what the sender thread delivered and confirm the
        // address/args of the first packet decode correctly. Some
        // datagrams may be dropped at the socket buffer boundary, but
        // at least one should arrive and decode.
        let mut buf = [0u8; 1024];
        let (n, _) = recv.recv_from(&mut buf).unwrap();
        let (_rest, pkt) = rosc::decoder::decode_udp(&buf[..n]).unwrap();
        let rosc::OscPacket::Message(m) = pkt else {
            panic!("expected message");
        };
        assert_eq!(m.addr, "/burst");
        assert!(matches!(m.args[0], rosc::OscType::Float(_)));
    }

    #[test]
    fn send_is_non_blocking_when_no_listener() {
        // With no one listening, `send_to` on the sender thread hits
        // the socket buffer boundary but the caller-side `send` is a
        // bounded channel push and returns immediately. A large burst
        // must not block or panic on the caller thread.
        let sink = OscSink::open("127.0.0.1:0", "127.0.0.1:1").unwrap();
        for i in 0..256 {
            let _ = sink.send_float("/burst", i as f32);
        }
    }

    #[test]
    fn drop_sink_joins_sender_thread() {
        // Dropping the sink signals shutdown and joins the sender
        // thread cleanly with no leaked thread and no panic.
        let sink = OscSink::open("127.0.0.1:0", "127.0.0.1:9999").unwrap();
        let _ = sink.send_float("/x", 1.0);
        drop(sink);
    }

    #[test]
    fn bounded_decoder_preserves_bundle_order_and_effective_timetags() {
        let later = OscTime::from((2_208_988_900, 0));
        let packet = OscPacket::Bundle(rosc::OscBundle {
            timetag: later,
            content: vec![
                message("/first", 1.0),
                OscPacket::Bundle(rosc::OscBundle {
                    timetag: OSC_IMMEDIATE,
                    content: vec![message("/second", 2.0)],
                }),
                message("/third", 3.0),
            ],
        });
        let decoded = decode_osc_datagram(&packet_bytes(&packet), OscDecodeLimits::default())
            .expect("bounded bundle decodes");
        assert_eq!(
            decoded
                .iter()
                .map(|event| event.message.addr.as_str())
                .collect::<Vec<_>>(),
            ["/first", "/second", "/third"]
        );
        assert!(decoded.iter().all(|event| event.timetag == Some(later)));
    }

    #[test]
    fn nested_bundle_cannot_precede_enclosing_timetag() {
        let packet = OscPacket::Bundle(rosc::OscBundle {
            timetag: OscTime::from((2_208_988_900, 0)),
            content: vec![OscPacket::Bundle(rosc::OscBundle {
                timetag: OscTime::from((2_208_988_899, 0)),
                content: vec![message("/early", 1.0)],
            })],
        });
        assert_eq!(
            decode_osc_datagram(&packet_bytes(&packet), OscDecodeLimits::default()).unwrap_err(),
            OscDatagramError::ReversedNestedTimetag
        );
    }

    #[test]
    fn structural_preflight_rejects_depth_and_packet_overload() {
        let nested = OscPacket::Bundle(rosc::OscBundle {
            timetag: OSC_IMMEDIATE,
            content: vec![OscPacket::Bundle(rosc::OscBundle {
                timetag: OSC_IMMEDIATE,
                content: vec![message("/deep", 1.0)],
            })],
        });
        let depth_error = decode_osc_datagram(
            &packet_bytes(&nested),
            OscDecodeLimits {
                max_bundle_depth: 1,
                ..OscDecodeLimits::default()
            },
        )
        .unwrap_err();
        assert_eq!(depth_error, OscDatagramError::BundleTooDeep(1));

        let wide = OscPacket::Bundle(rosc::OscBundle {
            timetag: OSC_IMMEDIATE,
            content: (0..8).map(|index| message("/wide", index as f32)).collect(),
        });
        let packet_error = decode_osc_datagram(
            &packet_bytes(&wide),
            OscDecodeLimits {
                max_packets_per_datagram: 4,
                ..OscDecodeLimits::default()
            },
        )
        .unwrap_err();
        assert_eq!(packet_error, OscDatagramError::TooManyPackets(4));
    }

    #[test]
    fn loopback_is_default_and_non_loopback_bind_requires_explicit_policy() {
        let input =
            OscInput::open(OscInputConfig::default()).expect("default loopback input opens");
        assert!(input.local_addr().ip().is_loopback());

        let Err(error) = OscInput::open(OscInputConfig {
            bind: "0.0.0.0:0".parse().unwrap(),
            ..OscInputConfig::default()
        }) else {
            panic!("wildcard bind is not loopback");
        };
        assert!(matches!(error, OscInputOpenError::UnauthorizedBind(_)));

        let explicit =
            OscInputAuthorization::explicit_ip_allow_list(["192.0.2.10".parse().unwrap()])
                .expect("exact source is explicit");
        assert!(explicit.permits_bind("0.0.0.0".parse().unwrap()));
        assert!(explicit.permits_source("192.0.2.10".parse().unwrap()));
        assert!(!explicit.permits_source("192.0.2.11".parse().unwrap()));
    }

    #[test]
    fn per_source_rate_state_never_grows_past_its_fixed_capacity() {
        let mut limiter = SourceRateLimiter::new(1, 2, 2);
        let now = Instant::now();
        let first: IpAddr = "192.0.2.1".parse().unwrap();
        let second: IpAddr = "192.0.2.2".parse().unwrap();
        assert!(matches!(
            limiter.admit_message(first, now),
            RateDecision::Accept
        ));
        assert!(matches!(
            limiter.admit_message(first, now),
            RateDecision::Accept
        ));
        assert!(matches!(
            limiter.admit_message(first, now),
            RateDecision::RateLimited
        ));
        assert!(matches!(
            limiter.admit_message(second, now),
            RateDecision::SourceTableFull
        ));
        assert_eq!(limiter.states.len(), 1);
        assert_eq!(limiter.states.capacity(), 1);
        assert!(matches!(
            limiter.admit_message(first, now + Duration::from_secs(1)),
            RateDecision::Accept
        ));
    }

    #[test]
    fn receive_worker_drops_queue_overload_without_blocking_or_growth() {
        let input = OscInput::open(OscInputConfig {
            limits: OscInputLimits {
                queue_capacity: 2,
                messages_per_source_per_second: 64,
                ..OscInputLimits::default()
            },
            ..OscInputConfig::default()
        })
        .expect("bounded input opens");
        let packet = OscPacket::Bundle(rosc::OscBundle {
            timetag: OSC_IMMEDIATE,
            content: (0..16)
                .map(|index| message("/flood", index as f32))
                .collect(),
        });
        let sender = UdpSocket::bind("127.0.0.1:0").unwrap();
        sender
            .send_to(&packet_bytes(&packet), input.local_addr())
            .unwrap();
        let snapshot =
            wait_for_snapshot(&input.monitor(), |snapshot| snapshot.messages_decoded == 16);
        assert_eq!(snapshot.queue_overflow_messages, 14);
        assert_eq!(snapshot.tracked_sources, 1);
        assert!(input.try_recv().is_some());
        assert!(input.try_recv().is_some());
        assert!(input.try_recv().is_none());
    }

    #[test]
    fn malformed_datagram_is_counted_and_never_reaches_consumer() {
        let input = OscInput::open(OscInputConfig::default()).expect("bounded input opens");
        let sender = UdpSocket::bind("127.0.0.1:0").unwrap();
        sender.send_to(b"not OSC", input.local_addr()).unwrap();
        let snapshot = wait_for_snapshot(&input.monitor(), |snapshot| {
            snapshot.malformed_datagrams == 1
        });
        assert_eq!(snapshot.datagrams_received, 1);
        assert_eq!(snapshot.messages_decoded, 0);
        assert!(input.try_recv().is_none());
    }

    #[test]
    fn live_receive_worker_detects_datagrams_larger_than_configured_bound() {
        let input = OscInput::open(OscInputConfig {
            limits: OscInputLimits {
                decode: OscDecodeLimits {
                    max_datagram_bytes: 8,
                    ..OscDecodeLimits::default()
                },
                ..OscInputLimits::default()
            },
            ..OscInputConfig::default()
        })
        .expect("small bounded input opens");
        let sender = UdpSocket::bind("127.0.0.1:0").unwrap();
        let encoded = packet_bytes(&message("/larger", 1.0));
        assert!(encoded.len() > 8);
        sender.send_to(&encoded, input.local_addr()).unwrap();
        let snapshot = wait_for_snapshot(&input.monitor(), |snapshot| {
            snapshot.oversized_datagrams == 1
        });
        assert_eq!(snapshot.datagrams_received, 1);
        assert_eq!(snapshot.messages_decoded, 0);
        assert_eq!(snapshot.malformed_datagrams, 0);
        assert!(input.try_recv().is_none());

        let valid = packet_bytes(&OscPacket::Message(OscMessage {
            addr: "/ok".to_owned(),
            args: Vec::new(),
        }));
        assert_eq!(valid.len(), 8);
        sender.send_to(&valid, input.local_addr()).unwrap();
        let accepted = input
            .receiver
            .recv_timeout(Duration::from_secs(2))
            .expect("an oversized datagram must not stop the receive worker");
        assert_eq!(accepted.message.addr, "/ok");
    }

    #[test]
    fn malformed_flood_is_rate_limited_before_decode() {
        let input = OscInput::open(OscInputConfig {
            limits: OscInputLimits {
                datagrams_per_source_per_second: 3,
                ..OscInputLimits::default()
            },
            ..OscInputConfig::default()
        })
        .expect("bounded input opens");
        let sender = UdpSocket::bind("127.0.0.1:0").unwrap();
        for _ in 0..32 {
            sender
                .send_to(b"malformed OSC", input.local_addr())
                .unwrap();
        }
        let snapshot = wait_for_snapshot(&input.monitor(), |snapshot| {
            snapshot.rate_limited_datagrams > 0
        });
        assert!(snapshot.datagrams_received <= 3);
        assert!(snapshot.malformed_datagrams <= 3);
        assert!(snapshot.rate_limited_datagrams > 0);
        assert_eq!(snapshot.messages_decoded, 0);
    }

    proptest! {
        #[test]
        fn arbitrary_bounded_datagrams_never_panic(bytes in prop::collection::vec(any::<u8>(), 0..2048)) {
            let _ = decode_osc_datagram(&bytes, OscDecodeLimits::default());
        }
    }
}
