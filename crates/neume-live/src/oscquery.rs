//! Bounded OSCQuery 1.0 discovery over the owner-backed endpoint namespace.
//!
//! The adapter publishes immutable metadata only. Current control values stay
//! with their semantic owners, and OSC writes continue through
//! [`crate::OscControlInput`] and [`crate::write_endpoint_in_namespace`].

mod mdns;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use arc_swap::ArcSwap;
use neume_bus::{EndpointAccess, EndpointDescriptor, EndpointNamespace, EndpointValueKind};
use serde_json::{Map, Value, json};
use thiserror::Error;

use crate::endpoint_publication::{EndpointPublication, EndpointRevision};

pub use mdns::{OscQueryMdnsConfig, OscQueryMdnsError};

const MAX_REQUEST_BYTES_HARD: usize = 1024 * 1024;
const MAX_HEADER_BYTES_HARD: usize = 256 * 1024;
const MAX_HEADER_COUNT_HARD: usize = 1024;
const MAX_BODY_BYTES_HARD: usize = 1024 * 1024;
const MAX_CONNECTIONS_HARD: usize = 4096;
const MAX_WORKERS_HARD: usize = 256;
const MAX_RESPONSE_BYTES_HARD: usize = 64 * 1024 * 1024;
const MAX_AUTHORIZED_CLIENTS: usize = 4096;
const MAX_BEARER_TOKEN_BYTES: usize = 4096;
const MAX_HOST_NAME_BYTES: usize = 255;
const MIN_TIMEOUT: Duration = Duration::from_millis(10);
const MAX_TIMEOUT: Duration = Duration::from_mins(1);
const OSCQUERY_ATTRIBUTES: &[&str] = &[
    "FULL_PATH",
    "CONTENTS",
    "TYPE",
    "ACCESS",
    "RANGE",
    "DESCRIPTION",
    "UNIT",
];

/// Fixed limits for the OSCQuery HTTP edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OscQueryLimits {
    /// Maximum bytes read before the end of an HTTP request header.
    pub max_request_bytes: usize,
    /// Maximum aggregate bytes occupied by header lines.
    pub max_header_bytes: usize,
    /// Maximum number of HTTP headers.
    pub max_header_count: usize,
    /// Maximum declared request body size. GET requests still reject bodies.
    pub max_body_bytes: usize,
    /// Maximum queued and active TCP connections.
    pub max_connections: usize,
    /// Fixed number of connection workers.
    pub worker_threads: usize,
    /// Maximum serialized bytes in one namespace response.
    pub max_response_bytes: usize,
    /// Per-connection read and write timeout.
    pub connection_timeout: Duration,
}

impl Default for OscQueryLimits {
    fn default() -> Self {
        Self {
            max_request_bytes: 16 * 1024,
            max_header_bytes: 12 * 1024,
            max_header_count: 64,
            max_body_bytes: 0,
            max_connections: 32,
            worker_threads: 4,
            max_response_bytes: 4 * 1024 * 1024,
            connection_timeout: Duration::from_secs(2),
        }
    }
}

/// Client and bind authorization for OSCQuery HTTP discovery.
#[derive(Clone, Default, PartialEq, Eq)]
pub enum OscQueryAuthorization {
    /// Bind to loopback and accept loopback clients without a token.
    #[default]
    LoopbackOnly,
    /// Permit a non-loopback bind for exact client IPs authenticated by one
    /// local bearer token.
    ExplicitIpAllowList {
        /// Exact authorized non-loopback client addresses.
        clients: Vec<IpAddr>,
        /// Nonempty bearer token required from every non-loopback client.
        bearer_token: String,
    },
}

impl fmt::Debug for OscQueryAuthorization {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LoopbackOnly => formatter.write_str("LoopbackOnly"),
            Self::ExplicitIpAllowList { clients, .. } => formatter
                .debug_struct("ExplicitIpAllowList")
                .field("clients", clients)
                .field("bearer_token", &"<redacted>")
                .finish(),
        }
    }
}

impl OscQueryAuthorization {
    /// Construct a sorted exact-IP allow list with a local bearer token.
    ///
    /// # Errors
    ///
    /// Returns [`OscQueryOpenError::InvalidConfiguration`] for an empty token,
    /// empty list, unspecified address, or duplicate address.
    pub fn explicit_ip_allow_list<I>(
        clients: I,
        bearer_token: impl Into<String>,
    ) -> Result<Self, OscQueryOpenError>
    where
        I: IntoIterator<Item = IpAddr>,
    {
        let mut clients = clients.into_iter().collect::<Vec<_>>();
        clients.sort_unstable();
        let bearer_token = bearer_token.into();
        if clients.is_empty()
            || clients.len() > MAX_AUTHORIZED_CLIENTS
            || clients
                .iter()
                .any(|address| address.is_unspecified() || address.is_multicast())
            || bearer_token.trim().is_empty()
            || bearer_token.len() > MAX_BEARER_TOKEN_BYTES
            || bearer_token.chars().any(char::is_control)
        {
            return Err(OscQueryOpenError::InvalidConfiguration(
                "the explicit OSCQuery authorization requires concrete client IPs and a nonempty token",
            ));
        }
        let before = clients.len();
        clients.dedup();
        if clients.len() != before {
            return Err(OscQueryOpenError::InvalidConfiguration(
                "the explicit OSCQuery client allow list contains duplicates",
            ));
        }
        Ok(Self::ExplicitIpAllowList {
            clients,
            bearer_token,
        })
    }

    fn permits_bind(&self, address: IpAddr) -> bool {
        address.is_loopback() || matches!(self, Self::ExplicitIpAllowList { .. })
    }

    fn permits_client(&self, address: IpAddr) -> bool {
        address.is_loopback()
            || matches!(self, Self::ExplicitIpAllowList { clients, .. } if clients.binary_search(&address).is_ok())
    }

    fn requires_token(&self, address: IpAddr) -> Option<&str> {
        if address.is_loopback() {
            return None;
        }
        match self {
            Self::LoopbackOnly => None,
            Self::ExplicitIpAllowList { bearer_token, .. } => Some(bearer_token),
        }
    }

    fn is_valid(&self) -> bool {
        match self {
            Self::LoopbackOnly => true,
            Self::ExplicitIpAllowList {
                clients,
                bearer_token,
            } => {
                !clients.is_empty()
                    && clients.len() <= MAX_AUTHORIZED_CLIENTS
                    && clients.windows(2).all(|pair| pair[0] < pair[1])
                    && clients
                        .iter()
                        .all(|address| !address.is_unspecified() && !address.is_multicast())
                    && !bearer_token.trim().is_empty()
                    && bearer_token.len() <= MAX_BEARER_TOKEN_BYTES
                    && !bearer_token.chars().any(char::is_control)
            }
        }
    }
}

/// Configuration for one bounded OSCQuery server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OscQueryServerConfig {
    /// HTTP bind address. The default is an ephemeral IPv4 loopback port.
    pub bind: SocketAddr,
    /// Bind, client-IP, and token authorization.
    pub authorization: OscQueryAuthorization,
    /// Fixed HTTP resource limits.
    pub limits: OscQueryLimits,
    /// Human-readable host name returned by `?HOST_INFO`.
    pub host_name: String,
    /// Existing OSC input address advertised to clients.
    pub osc_address: SocketAddr,
    /// Optional DNS-SD publication. Disabled by default.
    pub mdns: OscQueryMdnsConfig,
}

impl Default for OscQueryServerConfig {
    fn default() -> Self {
        Self {
            bind: SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0),
            authorization: OscQueryAuthorization::default(),
            limits: OscQueryLimits::default(),
            host_name: "Neume".to_owned(),
            osc_address: SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0),
            mdns: OscQueryMdnsConfig::Disabled,
        }
    }
}

/// Failure to derive one bounded OSCQuery document from endpoint metadata.
#[derive(Debug, Error)]
pub enum OscQueryDocumentError {
    /// The complete namespace document exceeded the configured bound.
    #[error("OSCQuery namespace document has {actual} bytes, exceeding limit {maximum}")]
    DocumentTooLarge {
        /// Serialized root document size.
        actual: usize,
        /// Configured maximum.
        maximum: usize,
    },
    /// Canonical JSON serialization failed.
    #[error("could not serialize OSCQuery namespace: {0}")]
    Json(#[from] serde_json::Error),
}

/// Failure to validate or open the HTTP and optional DNS-SD edges.
#[derive(Debug, Error)]
pub enum OscQueryOpenError {
    /// A fixed bound or authorization setting was invalid.
    #[error("invalid OSCQuery configuration: {0}")]
    InvalidConfiguration(&'static str),
    /// A non-loopback bind was requested without explicit authorization.
    #[error("OSCQuery non-loopback bind `{0}` requires explicit authorization")]
    UnauthorizedBind(SocketAddr),
    /// TCP listener or worker I/O failed.
    #[error("OSCQuery HTTP edge: {0}")]
    Io(#[from] std::io::Error),
    /// DNS-SD publication failed.
    #[error(transparent)]
    Mdns(#[from] OscQueryMdnsError),
    /// Initial protocol projection exceeded its configured response bound.
    #[error(transparent)]
    Document(#[from] OscQueryDocumentError),
    /// A fixed server worker could not be spawned.
    #[error("could not spawn OSCQuery worker")]
    Spawn,
}

/// Monotonic bounded-server telemetry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OscQueryServerSnapshot {
    /// Authorized TCP connections accepted.
    pub accepted_connections: u64,
    /// Connections rejected by client-IP authorization.
    pub unauthorized_clients: u64,
    /// Authorized non-loopback requests rejected by bearer authentication.
    pub authentication_rejections: u64,
    /// Connections rejected because the fixed queue was full.
    pub connection_overflows: u64,
    /// Malformed, oversized, or unsupported requests.
    pub bad_requests: u64,
    /// Requests for paths absent from the current revision.
    pub missing_paths: u64,
    /// Successful JSON responses.
    pub successful_responses: u64,
}

#[derive(Default)]
struct OscQueryMetrics {
    accepted_connections: AtomicU64,
    unauthorized_clients: AtomicU64,
    authentication_rejections: AtomicU64,
    connection_overflows: AtomicU64,
    bad_requests: AtomicU64,
    missing_paths: AtomicU64,
    successful_responses: AtomicU64,
}

struct OscQueryRenderedRevision {
    source: Arc<EndpointRevision>,
    document: OscQueryDocument,
}

impl OscQueryRenderedRevision {
    fn build(
        source: Arc<EndpointRevision>,
        max_response_bytes: usize,
    ) -> Result<Self, OscQueryDocumentError> {
        let document = OscQueryDocument::from_namespace(source.namespace(), max_response_bytes)?;
        Ok(Self { source, document })
    }
}

impl OscQueryMetrics {
    fn snapshot(&self) -> OscQueryServerSnapshot {
        OscQueryServerSnapshot {
            accepted_connections: self.accepted_connections.load(Ordering::Relaxed),
            unauthorized_clients: self.unauthorized_clients.load(Ordering::Relaxed),
            authentication_rejections: self.authentication_rejections.load(Ordering::Relaxed),
            connection_overflows: self.connection_overflows.load(Ordering::Relaxed),
            bad_requests: self.bad_requests.load(Ordering::Relaxed),
            missing_paths: self.missing_paths.load(Ordering::Relaxed),
            successful_responses: self.successful_responses.load(Ordering::Relaxed),
        }
    }
}

/// Running bounded OSCQuery HTTP and optional DNS-SD discovery edge.
pub struct OscQueryServer {
    local: SocketAddr,
    shutdown: Arc<AtomicBool>,
    listener_join: Option<JoinHandle<()>>,
    worker_joins: Vec<JoinHandle<()>>,
    metrics: Arc<OscQueryMetrics>,
    mdns: Option<mdns::OscQueryMdnsAdvertisement>,
}

impl OscQueryServer {
    /// Bind and start a server over one shared immutable publication.
    ///
    /// # Errors
    ///
    /// Returns [`OscQueryOpenError`] for invalid limits or authorization,
    /// socket failures, DNS-SD failures, or worker spawn failures.
    pub fn bind(
        publication: &Arc<EndpointPublication>,
        config: OscQueryServerConfig,
    ) -> Result<Self, OscQueryOpenError> {
        validate_server_config(&config)?;
        if !config.authorization.permits_bind(config.bind.ip()) {
            return Err(OscQueryOpenError::UnauthorizedBind(config.bind));
        }
        let listener = TcpListener::bind(config.bind)?;
        listener.set_nonblocking(true)?;
        let local = listener.local_addr()?;
        let rendered = Arc::new(ArcSwap::from_pointee(OscQueryRenderedRevision::build(
            publication.snapshot(),
            config.limits.max_response_bytes,
        )?));
        let mdns =
            mdns::OscQueryMdnsAdvertisement::open(&config.mdns, &config.authorization, local)?;

        let queued_connections = config
            .limits
            .max_connections
            .saturating_sub(config.limits.worker_threads);
        let (sender, receiver) = crossbeam_channel::bounded::<TcpStream>(queued_connections);
        let shutdown = Arc::new(AtomicBool::new(false));
        let metrics = Arc::new(OscQueryMetrics::default());
        let mut worker_joins = Vec::with_capacity(config.limits.worker_threads);
        let host_info = Arc::new(host_info_json(&config.host_name, config.osc_address));
        for worker_index in 0..config.limits.worker_threads {
            let receiver = receiver.clone();
            let publication = Arc::clone(publication);
            let rendered = Arc::clone(&rendered);
            let shutdown = Arc::clone(&shutdown);
            let metrics = Arc::clone(&metrics);
            let authorization = config.authorization.clone();
            let host_info = Arc::clone(&host_info);
            let limits = config.limits;
            let join = std::thread::Builder::new()
                .name(format!("neume-oscquery-http-{worker_index}"))
                .spawn(move || {
                    while !shutdown.load(Ordering::Acquire) {
                        match receiver.recv_timeout(Duration::from_millis(20)) {
                            Ok(stream) => handle_connection(
                                stream,
                                &publication,
                                &rendered,
                                &authorization,
                                &host_info,
                                limits,
                                &metrics,
                            ),
                            Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
                            Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
                        }
                    }
                })
                .map_err(|_| OscQueryOpenError::Spawn)?;
            worker_joins.push(join);
        }

        let listener_shutdown = Arc::clone(&shutdown);
        let listener_metrics = Arc::clone(&metrics);
        let authorization = config.authorization;
        let listener_join = std::thread::Builder::new()
            .name("neume-oscquery-listener".to_owned())
            .spawn(move || {
                while !listener_shutdown.load(Ordering::Acquire) {
                    match listener.accept() {
                        Ok((mut stream, source)) => {
                            if !authorization.permits_client(source.ip()) {
                                listener_metrics
                                    .unauthorized_clients
                                    .fetch_add(1, Ordering::Relaxed);
                                let _ = write_status(&mut stream, 403, "Forbidden", None, 0);
                                continue;
                            }
                            listener_metrics
                                .accepted_connections
                                .fetch_add(1, Ordering::Relaxed);
                            if let Err(error) = sender.try_send(stream) {
                                listener_metrics
                                    .connection_overflows
                                    .fetch_add(1, Ordering::Relaxed);
                                let mut stream = error.into_inner();
                                let _ =
                                    write_status(&mut stream, 503, "Service Unavailable", None, 0);
                            }
                        }
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(2));
                        }
                        Err(_) => break,
                    }
                }
            })
            .map_err(|_| OscQueryOpenError::Spawn)?;

        Ok(Self {
            local,
            shutdown,
            listener_join: Some(listener_join),
            worker_joins,
            metrics,
            mdns,
        })
    }

    /// Local HTTP address selected by the operating system.
    #[must_use]
    pub const fn local_addr(&self) -> SocketAddr {
        self.local
    }

    /// Sample bounded edge telemetry.
    #[must_use]
    pub fn snapshot(&self) -> OscQueryServerSnapshot {
        self.metrics.snapshot()
    }
}

impl Drop for OscQueryServer {
    fn drop(&mut self) {
        self.mdns.take();
        self.shutdown.store(true, Ordering::Release);
        let _ = TcpStream::connect_timeout(&self.local, Duration::from_millis(20));
        if let Some(join) = self.listener_join.take() {
            let _ = join.join();
        }
        for join in self.worker_joins.drain(..) {
            let _ = join.join();
        }
    }
}

fn validate_server_config(config: &OscQueryServerConfig) -> Result<(), OscQueryOpenError> {
    let limits = config.limits;
    if limits.max_request_bytes == 0
        || limits.max_request_bytes > MAX_REQUEST_BYTES_HARD
        || limits.max_header_bytes == 0
        || limits.max_header_bytes > MAX_HEADER_BYTES_HARD
        || limits.max_header_count == 0
        || limits.max_header_count > MAX_HEADER_COUNT_HARD
        || limits.max_body_bytes > MAX_BODY_BYTES_HARD
        || limits.max_connections == 0
        || limits.max_connections > MAX_CONNECTIONS_HARD
        || limits.worker_threads == 0
        || limits.worker_threads > limits.max_connections
        || limits.worker_threads > MAX_WORKERS_HARD
        || limits.max_response_bytes == 0
        || limits.max_response_bytes > MAX_RESPONSE_BYTES_HARD
        || limits.connection_timeout < MIN_TIMEOUT
        || limits.connection_timeout > MAX_TIMEOUT
        || config.host_name.trim().is_empty()
        || config.host_name.len() > MAX_HOST_NAME_BYTES
        || config.host_name.chars().any(char::is_control)
        || !config.authorization.is_valid()
    {
        return Err(OscQueryOpenError::InvalidConfiguration(
            "request, header, body, connection, worker, response, timeout, or host-name limit is invalid",
        ));
    }
    if config.osc_address.port() == 0 {
        return Err(OscQueryOpenError::InvalidConfiguration(
            "the advertised OSC input port must be nonzero",
        ));
    }
    Ok(())
}

#[derive(Default)]
struct NamespaceNode {
    descriptor: Option<Value>,
    children: BTreeMap<String, NamespaceNode>,
}

struct OscQueryDocument {
    root: Value,
}

impl OscQueryDocument {
    fn from_namespace(
        namespace: &EndpointNamespace,
        max_response_bytes: usize,
    ) -> Result<Self, OscQueryDocumentError> {
        let mut root = NamespaceNode::default();
        for descriptor in namespace.endpoints() {
            let encoded_path = descriptor.path().to_string();
            let encoded_segments = encoded_path
                .strip_prefix('/')
                .expect("endpoint paths are absolute")
                .split('/');
            let mut node = &mut root;
            for segment in encoded_segments {
                node = node.children.entry(segment.to_owned()).or_default();
            }
            node.descriptor = Some(descriptor_json(descriptor));
        }
        let root = build_node_json(&root, "/");
        let root_bytes = serde_json::to_vec(&root)?;
        if root_bytes.len() > max_response_bytes {
            return Err(OscQueryDocumentError::DocumentTooLarge {
                actual: root_bytes.len(),
                maximum: max_response_bytes,
            });
        }
        Ok(Self { root })
    }

    fn node(&self, path: &str) -> Option<&Value> {
        if path == "/" {
            return Some(&self.root);
        }
        let segments = path.strip_prefix('/')?.split('/');
        let mut node = &self.root;
        for segment in segments {
            node = node.get("CONTENTS")?.get(segment)?;
        }
        Some(node)
    }
}

fn descriptor_json(descriptor: &EndpointDescriptor) -> Value {
    let mut object = Map::new();
    object.insert(
        "FULL_PATH".to_owned(),
        Value::String(descriptor.path().to_string()),
    );
    object.insert(
        "TYPE".to_owned(),
        Value::String(osc_type_tag(descriptor.value_kind()).to_owned()),
    );
    object.insert(
        "ACCESS".to_owned(),
        Value::from(oscquery_access(descriptor.access())),
    );
    if let Some(range) = descriptor.range() {
        object.insert(
            "RANGE".to_owned(),
            json!([{ "MIN": range.minimum(), "MAX": range.maximum() }]),
        );
    } else if let EndpointValueKind::Enum { choices } = descriptor.value_kind() {
        object.insert("RANGE".to_owned(), json!([{ "VALS": choices }]));
    }
    object.insert(
        "DESCRIPTION".to_owned(),
        Value::String(descriptor.label().to_owned()),
    );
    if let Some(unit) = descriptor.unit() {
        object.insert("UNIT".to_owned(), json!([unit.as_str()]));
    }
    Value::Object(object)
}

fn osc_type_tag(kind: &EndpointValueKind) -> &'static str {
    match kind {
        EndpointValueKind::Trigger => "",
        EndpointValueKind::Boolean => "T",
        EndpointValueKind::Integer => "h",
        EndpointValueKind::Float => "f",
        EndpointValueKind::Text | EndpointValueKind::Enum { .. } => "s",
    }
}

fn oscquery_access(access: EndpointAccess) -> u8 {
    match access {
        EndpointAccess::ReadOnly => 1,
        EndpointAccess::WriteOnly => 2,
        EndpointAccess::ReadWrite => 3,
    }
}

fn build_node_json(node: &NamespaceNode, full_path: &str) -> Value {
    let mut object = if let Some(Value::Object(object)) = node.descriptor.clone() {
        object
    } else {
        let mut object = Map::new();
        object.insert("FULL_PATH".to_owned(), Value::String(full_path.to_owned()));
        object
    };
    if !node.children.is_empty() {
        let mut contents = Map::new();
        for (segment, child) in &node.children {
            let child_path = if full_path == "/" {
                format!("/{segment}")
            } else {
                format!("{full_path}/{segment}")
            };
            contents.insert(segment.clone(), build_node_json(child, &child_path));
        }
        object.insert("CONTENTS".to_owned(), Value::Object(contents));
    }
    Value::Object(object)
}

fn host_info_json(host_name: &str, osc_address: SocketAddr) -> Value {
    json!({
        "NAME": host_name,
        "OSC_IP": osc_address.ip().to_string(),
        "OSC_PORT": osc_address.port(),
        "OSC_TRANSPORT": "UDP",
        "EXTENSIONS": {
            "ACCESS": true,
            "RANGE": true,
            "DESCRIPTION": true,
            "UNIT": true
        }
    })
}

struct HttpRequest {
    path: String,
    attributes: BTreeSet<String>,
    authorization: Option<String>,
}

fn handle_connection(
    mut stream: TcpStream,
    publication: &EndpointPublication,
    rendered: &ArcSwap<OscQueryRenderedRevision>,
    authorization: &OscQueryAuthorization,
    host_info: &Value,
    limits: OscQueryLimits,
    metrics: &OscQueryMetrics,
) {
    // Some platforms inherit the listener's nonblocking mode on accept.
    if stream
        .set_nonblocking(false)
        .and_then(|()| stream.set_read_timeout(Some(limits.connection_timeout)))
        .and_then(|()| stream.set_write_timeout(Some(limits.connection_timeout)))
        .is_err()
    {
        return;
    }
    let source = stream.peer_addr().ok();
    let request = match read_request(&mut stream, limits) {
        Ok(request) => request,
        Err(status) => {
            metrics.bad_requests.fetch_add(1, Ordering::Relaxed);
            let _ = write_status(&mut stream, status.0, status.1, None, 0);
            return;
        }
    };
    if let Some(expected) = source.and_then(|source| authorization.requires_token(source.ip()))
        && request.authorization.as_deref() != Some(expected)
    {
        metrics
            .authentication_rejections
            .fetch_add(1, Ordering::Relaxed);
        let _ = write_status(&mut stream, 401, "Unauthorized", None, 0);
        return;
    }
    let source = publication.snapshot();
    let current = rendered.load_full();
    let rendered = if Arc::ptr_eq(&source, &current.source) {
        current
    } else {
        let Ok(replacement) = OscQueryRenderedRevision::build(source, limits.max_response_bytes)
        else {
            let _ = write_status(&mut stream, 500, "Internal Server Error", None, 0);
            return;
        };
        let replacement = Arc::new(replacement);
        rendered.store(Arc::clone(&replacement));
        replacement
    };
    let revision = rendered.source.revision();
    let response = match query_response(&rendered.document, host_info, &request) {
        Ok(response) => response,
        Err(QueryError::Missing) => {
            metrics.missing_paths.fetch_add(1, Ordering::Relaxed);
            let _ = write_status(&mut stream, 404, "Not Found", Some(revision), 0);
            return;
        }
        Err(QueryError::NoContent) => {
            let _ = write_status(&mut stream, 204, "No Content", Some(revision), 0);
            return;
        }
        Err(QueryError::Unsupported) => {
            metrics.bad_requests.fetch_add(1, Ordering::Relaxed);
            let _ = write_status(&mut stream, 400, "Bad Request", Some(revision), 0);
            return;
        }
    };
    let body = match serde_json::to_vec(&response) {
        Ok(body) if body.len() <= limits.max_response_bytes => body,
        _ => {
            let _ = write_status(&mut stream, 500, "Internal Server Error", Some(revision), 0);
            return;
        }
    };
    if write_status(&mut stream, 200, "OK", Some(revision), body.len())
        .and_then(|()| stream.write_all(&body))
        .is_ok()
    {
        metrics.successful_responses.fetch_add(1, Ordering::Relaxed);
    }
}

fn read_request(
    stream: &mut TcpStream,
    limits: OscQueryLimits,
) -> Result<HttpRequest, (u16, &'static str)> {
    let mut bytes = vec![0u8; limits.max_request_bytes];
    let mut length = 0usize;
    let header_end = loop {
        if length == bytes.len() {
            return Err((413, "Payload Too Large"));
        }
        let read = stream
            .read(&mut bytes[length..])
            .map_err(|_| (400, "Bad Request"))?;
        if read == 0 {
            return Err((400, "Bad Request"));
        }
        length += read;
        if let Some(end) = bytes[..length]
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
        {
            break end + 4;
        }
    };
    if header_end > limits.max_header_bytes {
        return Err((431, "Request Header Fields Too Large"));
    }
    let header = std::str::from_utf8(&bytes[..header_end]).map_err(|_| (400, "Bad Request"))?;
    let mut lines = header[..header.len() - 4].split("\r\n");
    let request_line = lines.next().ok_or((400, "Bad Request"))?;
    let mut request_parts = request_line.split_ascii_whitespace();
    let method = request_parts.next().ok_or((400, "Bad Request"))?;
    let target = request_parts.next().ok_or((400, "Bad Request"))?;
    let version = request_parts.next().ok_or((400, "Bad Request"))?;
    if request_parts.next().is_some() || method != "GET" || version != "HTTP/1.1" {
        return Err((405, "Method Not Allowed"));
    }
    let mut authorization = None;
    let mut content_length = None;
    let mut host_seen = false;
    let mut header_count = 0usize;
    for line in lines {
        header_count += 1;
        if header_count > limits.max_header_count {
            return Err((431, "Request Header Fields Too Large"));
        }
        let (name, value) = line.split_once(':').ok_or((400, "Bad Request"))?;
        if !valid_header_name(name) {
            return Err((400, "Bad Request"));
        }
        let value = value.trim();
        if name.eq_ignore_ascii_case("content-length") {
            if content_length.is_some() {
                return Err((400, "Bad Request"));
            }
            content_length = Some(value.parse().map_err(|_| (400, "Bad Request"))?);
        } else if name.eq_ignore_ascii_case("authorization") {
            if authorization.is_some() {
                return Err((400, "Bad Request"));
            }
            let token = value.strip_prefix("Bearer ").ok_or((400, "Bad Request"))?;
            authorization = Some(token.to_owned());
        } else if name.eq_ignore_ascii_case("host") {
            if host_seen || value.is_empty() {
                return Err((400, "Bad Request"));
            }
            host_seen = true;
        } else if name.eq_ignore_ascii_case("transfer-encoding") {
            return Err((400, "Bad Request"));
        }
    }
    if !host_seen {
        return Err((400, "Bad Request"));
    }
    let content_length = content_length.unwrap_or(0);
    if content_length > limits.max_body_bytes {
        return Err((413, "Payload Too Large"));
    }
    if content_length > 0 || length > header_end {
        return Err((400, "Bad Request"));
    }
    let target = target.split_once('#').map_or(target, |(target, _)| target);
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    if !path.starts_with('/') {
        return Err((400, "Bad Request"));
    }
    let attributes = query
        .split('&')
        .filter(|attribute| !attribute.is_empty())
        .map(str::to_owned)
        .collect();
    Ok(HttpRequest {
        path: path.to_owned(),
        attributes,
        authorization,
    })
}

fn valid_header_name(name: &str) -> bool {
    !name.is_empty()
        && name.bytes().all(|byte| {
            byte.is_ascii_alphanumeric()
                || matches!(
                    byte,
                    b'!' | b'#'
                        | b'$'
                        | b'%'
                        | b'&'
                        | b'\''
                        | b'*'
                        | b'+'
                        | b'-'
                        | b'.'
                        | b'^'
                        | b'_'
                        | b'`'
                        | b'|'
                        | b'~'
                )
        })
}

enum QueryError {
    Missing,
    NoContent,
    Unsupported,
}

fn query_response(
    document: &OscQueryDocument,
    host_info: &Value,
    request: &HttpRequest,
) -> Result<Value, QueryError> {
    if request.attributes.contains("HOST_INFO") {
        return (request.attributes.len() == 1)
            .then(|| host_info.clone())
            .ok_or(QueryError::Unsupported);
    }
    let node = document.node(&request.path).ok_or(QueryError::Missing)?;
    if request.attributes.is_empty() {
        return Ok(node.clone());
    }
    if request.attributes.contains("VALUE") {
        return Err(QueryError::NoContent);
    }
    if request
        .attributes
        .iter()
        .any(|attribute| !OSCQUERY_ATTRIBUTES.contains(&attribute.as_str()))
    {
        return Err(QueryError::Unsupported);
    }
    let Value::Object(node) = node else {
        unreachable!("OSCQuery nodes are objects");
    };
    let mut selected = Map::new();
    for attribute in &request.attributes {
        if let Some(value) = node.get(attribute) {
            selected.insert(attribute.clone(), value.clone());
        }
    }
    Ok(Value::Object(selected))
}

fn write_status(
    stream: &mut TcpStream,
    code: u16,
    reason: &str,
    revision: Option<u64>,
    content_length: usize,
) -> std::io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {code} {reason}\r\nContent-Type: application/json\r\nContent-Length: {content_length}\r\nConnection: close\r\nCache-Control: no-cache\r\n"
    )?;
    if let Some(revision) = revision {
        write!(stream, "ETag: W/\"neume-{revision}\"\r\n")?;
    }
    stream.write_all(b"\r\n")
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use neume_bus::{EndpointPath, EndpointRange};

    use super::*;

    fn namespace() -> EndpointNamespace {
        EndpointNamespace::new(vec![
            EndpointDescriptor::new(
                EndpointPath::from_str("/transport/play").unwrap(),
                "Play",
                EndpointValueKind::Trigger,
                EndpointAccess::WriteOnly,
            )
            .unwrap(),
            EndpointDescriptor::new(
                EndpointPath::from_str("/tracks/lead/pan").unwrap(),
                "Lead pan",
                EndpointValueKind::Float,
                EndpointAccess::ReadWrite,
            )
            .unwrap()
            .with_range(EndpointRange::new(-1.0, 1.0, None).unwrap())
            .unwrap(),
            EndpointDescriptor::new(
                EndpointPath::from_str("/plugins/lead/7").unwrap(),
                "Cutoff",
                EndpointValueKind::Float,
                EndpointAccess::ReadWrite,
            )
            .unwrap()
            .with_range(EndpointRange::new(20.0, 20_000.0, None).unwrap())
            .unwrap(),
            EndpointDescriptor::new(
                EndpointPath::from_str("/status/name").unwrap(),
                "Session name",
                EndpointValueKind::Text,
                EndpointAccess::ReadOnly,
            )
            .unwrap(),
        ])
        .unwrap()
    }

    fn http_get(address: SocketAddr, target: &str) -> (String, Value) {
        let mut stream = TcpStream::connect(address).unwrap();
        write!(
            stream,
            "GET {target} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut response = Vec::new();
        stream.read_to_end(&mut response).unwrap();
        let response = String::from_utf8(response).unwrap();
        let (_, body) = response.split_once("\r\n\r\n").unwrap();
        let json = if body.is_empty() {
            Value::Null
        } else {
            serde_json::from_str(body).unwrap()
        };
        (response, json)
    }

    fn http_raw(address: SocketAddr, request: &str) -> String {
        let mut stream = TcpStream::connect(address).unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        let mut response = String::new();
        if let Err(error) = stream.read_to_string(&mut response)
            && error.kind() != std::io::ErrorKind::ConnectionReset
        {
            panic!("raw HTTP response failed: {error}");
        }
        response
    }

    #[test]
    fn canonical_document_contains_metadata_but_no_mutable_values() {
        let document = OscQueryDocument::from_namespace(&namespace(), 64 * 1024).unwrap();
        let text = serde_json::to_string(&document.root).unwrap();
        assert!(text.contains("FULL_PATH"));
        assert!(text.contains("CONTENTS"));
        assert!(text.contains("RANGE"));
        assert!(!text.contains("VALUE"));
        assert_eq!(document.node("/transport/play").unwrap()["TYPE"], json!(""));
        assert_eq!(document.node("/status/name").unwrap()["ACCESS"], json!(1));
        assert_eq!(
            document.node("/transport/play").unwrap()["ACCESS"],
            json!(2)
        );
        assert_eq!(
            document.node("/tracks/lead/pan").unwrap()["ACCESS"],
            json!(3)
        );
    }

    #[test]
    fn deep_namespace_is_retained_as_one_nested_tree() {
        let segments = (0..64).map(|index| format!("n{index}")).collect::<Vec<_>>();
        let path = EndpointPath::from_segments(segments.clone()).unwrap();
        let encoded_path = path.to_string();
        let namespace = EndpointNamespace::new(vec![
            EndpointDescriptor::new(
                path,
                "Deep endpoint",
                EndpointValueKind::Float,
                EndpointAccess::ReadWrite,
            )
            .unwrap(),
        ])
        .unwrap();
        let document = OscQueryDocument::from_namespace(&namespace, 64 * 1024).unwrap();
        assert_eq!(
            document.node(&encoded_path).unwrap()["FULL_PATH"].as_str(),
            Some(encoded_path.as_str())
        );
        assert_eq!(nested_node_count(&document.root), segments.len() + 1);
    }

    fn nested_node_count(node: &Value) -> usize {
        1 + node
            .get("CONTENTS")
            .and_then(Value::as_object)
            .map_or(0, |contents| {
                contents.values().map(nested_node_count).sum::<usize>()
            })
    }

    #[test]
    fn real_loopback_http_client_reads_host_info_and_subtrees() {
        let publication = Arc::new(EndpointPublication::new(namespace()));
        let server = OscQueryServer::bind(
            &publication,
            OscQueryServerConfig {
                osc_address: "127.0.0.1:9000".parse().unwrap(),
                ..OscQueryServerConfig::default()
            },
        )
        .unwrap();

        let (headers, host) = http_get(server.local_addr(), "/ignored?HOST_INFO");
        assert!(headers.starts_with("HTTP/1.1 200 OK"));
        assert_eq!(host["OSC_PORT"], 9000);
        assert_eq!(host["EXTENSIONS"]["VALUE"], Value::Null);
        assert_eq!(host["EXTENSIONS"]["PATH_CHANGED"], Value::Null);

        let (_, plugin) = http_get(server.local_addr(), "/plugins/lead/7");
        assert_eq!(plugin["FULL_PATH"], "/plugins/lead/7");
        assert_eq!(plugin["TYPE"], "f");
        assert_eq!(plugin["ACCESS"], 3);
        assert_eq!(plugin["RANGE"][0]["MIN"], 20.0);

        let (_, fragment) = http_get(server.local_addr(), "/plugins/lead/7#ignored-client-state");
        assert_eq!(fragment["FULL_PATH"], "/plugins/lead/7");
    }

    #[test]
    fn publication_revision_replaces_paths_and_stale_path_is_404() {
        let publication = Arc::new(EndpointPublication::new(namespace()));
        let server = OscQueryServer::bind(
            &publication,
            OscQueryServerConfig {
                osc_address: "127.0.0.1:9001".parse().unwrap(),
                ..OscQueryServerConfig::default()
            },
        )
        .unwrap();
        let (before, _) = http_get(server.local_addr(), "/plugins/lead/7");
        assert!(before.contains("ETag: W/\"neume-0\""));

        publication
            .publish(
                1,
                EndpointNamespace::new(vec![
                    EndpointDescriptor::new(
                        EndpointPath::from_str("/transport/play").unwrap(),
                        "Play",
                        EndpointValueKind::Trigger,
                        EndpointAccess::WriteOnly,
                    )
                    .unwrap(),
                ])
                .unwrap(),
            )
            .unwrap();
        let (removed, body) = http_get(server.local_addr(), "/plugins/lead/7");
        assert!(removed.starts_with("HTTP/1.1 404 Not Found"));
        assert!(removed.contains("ETag: W/\"neume-1\""));
        assert_eq!(body, Value::Null);
    }

    #[test]
    fn waits_for_the_rest_of_a_fragmented_http_header() {
        let publication = Arc::new(EndpointPublication::new(namespace()));
        let server = OscQueryServer::bind(
            &publication,
            OscQueryServerConfig {
                osc_address: "127.0.0.1:9000".parse().unwrap(),
                ..OscQueryServerConfig::default()
            },
        )
        .unwrap();
        let mut stream = TcpStream::connect(server.local_addr()).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        stream
            .write_all(b"GET /transport/play HTTP/1.1\r\n")
            .unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(1);
        while server.snapshot().accepted_connections == 0 {
            assert!(
                std::time::Instant::now() < deadline,
                "client was not accepted"
            );
            std::thread::sleep(Duration::from_millis(2));
        }
        std::thread::sleep(Duration::from_millis(20));
        stream.write_all(b"Host: localhost\r\n\r\n").unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        assert!(response.starts_with("HTTP/1.1 200 OK"));
    }

    #[test]
    fn oversized_headers_and_request_bodies_are_rejected() {
        let publication = Arc::new(EndpointPublication::new(namespace()));
        let server = OscQueryServer::bind(
            &publication,
            OscQueryServerConfig {
                osc_address: "127.0.0.1:9002".parse().unwrap(),
                limits: OscQueryLimits {
                    max_request_bytes: 128,
                    max_header_bytes: 96,
                    max_header_count: 4,
                    ..OscQueryLimits::default()
                },
                ..OscQueryServerConfig::default()
            },
        )
        .unwrap();
        let response = http_raw(
            server.local_addr(),
            &format!(
                "GET / HTTP/1.1\r\nHost: localhost\r\nX-Long: {}\r\n\r\n",
                "x".repeat(60)
            ),
        );
        assert!(response.starts_with("HTTP/1.1 431 Request Header Fields Too Large"));

        let body = http_raw(
            server.local_addr(),
            "GET / HTTP/1.1\r\nHost: localhost\r\nContent-Length: 1\r\n\r\n",
        );
        assert!(body.starts_with("HTTP/1.1 413 Payload Too Large"));

        let smuggled = http_raw(
            server.local_addr(),
            "GET / HTTP/1.1\r\nHost: localhost\r\nTransfer-Encoding: chunked\r\n\r\n",
        );
        assert!(smuggled.starts_with("HTTP/1.1 400 Bad Request"));
    }

    #[test]
    fn directly_constructed_authorization_must_still_satisfy_invariants() {
        let config = OscQueryServerConfig {
            authorization: OscQueryAuthorization::ExplicitIpAllowList {
                clients: vec!["192.0.2.2".parse().unwrap(), "192.0.2.1".parse().unwrap()],
                bearer_token: "token".to_owned(),
            },
            osc_address: "127.0.0.1:9003".parse().unwrap(),
            ..OscQueryServerConfig::default()
        };
        let publication = Arc::new(EndpointPublication::new(namespace()));
        assert!(matches!(
            OscQueryServer::bind(&publication, config),
            Err(OscQueryOpenError::InvalidConfiguration(_))
        ));
    }
}
