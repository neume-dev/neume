//! Locally authenticated JSON-RPC adapter for the live application port.
//!
//! Framing is shared with the language server through `neume-jsonrpc`.
//! Authentication and method translation remain at this protocol edge.

use std::collections::BTreeMap;
use std::io::{self, BufReader, Read, Write};
use std::sync::Mutex;

use serde_json::{Value, json};

use crate::{
    APPLICATION_PROTOCOL_VERSION, ApplicationCommandEnvelope, ApplicationDocumentRead,
    ApplicationError, ApplicationRuntimeBoundary, ApplicationSubscription, LiveApplicationPort,
    ProtocolVersion,
};

/// Origin class supplied by the transport adapter after accepting a client.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalClientOrigin {
    /// Same-process or inherited standard-I/O client.
    LocalProcess,
    /// Loopback TCP or local datagram client.
    Loopback,
    /// Any non-loopback network peer.
    Remote,
}

/// Credentials supplied out of band by a local protocol transport.
#[derive(Clone, Copy, Debug)]
pub struct LocalRequestContext<'a> {
    /// Transport-verified origin class.
    pub origin: LocalClientOrigin,
    /// Bearer token from transport metadata, never from an application command.
    pub bearer: Option<&'a str>,
}

/// Exact local bearer policy for one adapter instance.
pub struct LocalAuthPolicy {
    bearer: Box<str>,
}

impl std::fmt::Debug for LocalAuthPolicy {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("LocalAuthPolicy")
            .field("bearer", &"<redacted>")
            .finish()
    }
}

impl LocalAuthPolicy {
    /// Require an exact nonempty bearer token from local clients.
    pub fn new(bearer: impl Into<Box<str>>) -> Result<Self, JsonRpcAdapterError> {
        let bearer = bearer.into();
        if bearer.is_empty() || bearer.trim() != bearer.as_ref() {
            return Err(JsonRpcAdapterError::InvalidBearerPolicy);
        }
        Ok(Self { bearer })
    }

    fn authorize(&self, context: LocalRequestContext<'_>) -> Result<(), JsonRpcAdapterError> {
        if context.origin == LocalClientOrigin::Remote {
            return Err(JsonRpcAdapterError::RemoteClientRejected);
        }
        if context.bearer != Some(self.bearer.as_ref()) {
            return Err(JsonRpcAdapterError::Unauthorized);
        }
        Ok(())
    }
}

/// Locally authenticated edge adapter over the single in-process port.
pub struct JsonRpcApplicationAdapter<'a, R: ApplicationRuntimeBoundary> {
    port: &'a LiveApplicationPort<R>,
    auth: LocalAuthPolicy,
    subscriptions: Mutex<BTreeMap<u64, ApplicationSubscription>>,
}

impl<'a, R: ApplicationRuntimeBoundary> JsonRpcApplicationAdapter<'a, R> {
    /// Bind JSON-RPC translation to an existing in-process application port.
    #[must_use]
    pub fn new(port: &'a LiveApplicationPort<R>, auth: LocalAuthPolicy) -> Self {
        Self {
            port,
            auth,
            subscriptions: Mutex::new(BTreeMap::new()),
        }
    }

    /// Validate and handle one decoded JSON-RPC request.
    ///
    /// Authentication is supplied by the transport and checked before method
    /// decoding. The returned value is always a JSON-RPC response.
    #[must_use]
    pub fn handle(&self, request: &Value, context: LocalRequestContext<'_>) -> Value {
        let id = request.get("id").cloned().unwrap_or(Value::Null);
        let response = self
            .auth
            .authorize(context)
            .and_then(|()| validate_request(request))
            .and_then(|(method, params)| self.dispatch(method, params));
        match response {
            Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
            Err(error) => json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": {
                    "code": error.code(),
                    "message": error.to_string(),
                    "data": error.revision_data()
                }
            }),
        }
    }

    /// Serve decoded requests over the shared bounded Content-Length framing.
    ///
    /// This method runs only for the caller-provided streams. It does not bind
    /// a socket or create an always-running daemon.
    pub fn serve(
        &self,
        input: impl Read,
        mut output: impl Write,
        context: LocalRequestContext<'_>,
    ) -> io::Result<()> {
        let mut input = BufReader::new(input);
        while let Some(request) =
            neume_jsonrpc::read_message(&mut input, neume_jsonrpc::DEFAULT_MAX_MESSAGE_BYTES)?
        {
            let response = self.handle(&request, context);
            neume_jsonrpc::write_message(&mut output, &response)?;
        }
        Ok(())
    }

    fn dispatch(&self, method: &str, params: &Value) -> Result<Value, JsonRpcAdapterError> {
        match method {
            "neume/negotiate" => {
                let offered = serde_json::from_value::<Vec<ProtocolVersion>>(
                    params.get("versions").cloned().ok_or_else(|| {
                        JsonRpcAdapterError::InvalidParams("versions are required".to_owned())
                    })?,
                )
                .map_err(|error| JsonRpcAdapterError::InvalidParams(error.to_string()))?;
                let selected = self.port.negotiate(&offered)?;
                Ok(serde_json::to_value(selected).expect("protocol version serializes"))
            }
            "neume/command" => {
                let envelope = serde_json::from_value::<ApplicationCommandEnvelope>(
                    params.get("envelope").cloned().ok_or_else(|| {
                        JsonRpcAdapterError::InvalidParams(
                            "command envelope is required".to_owned(),
                        )
                    })?,
                )
                .map_err(|error| JsonRpcAdapterError::InvalidParams(error.to_string()))?;
                Ok(serde_json::to_value(self.port.execute(envelope)?)
                    .expect("command outcome serializes"))
            }
            "neume/query" => self.query(params),
            "neume/subscribe" => {
                let version = version_param(params)?;
                let after_revision = u64_param(params, "after_revision")?;
                let subscription = self.port.subscribe(version, after_revision)?;
                let id = subscription.id();
                let report = subscription.report();
                self.subscriptions
                    .lock()
                    .map_err(|_| JsonRpcAdapterError::StateUnavailable)?
                    .insert(id, subscription);
                Ok(json!({"subscription_id": id, "report": report}))
            }
            "neume/subscriptionNext" => {
                let id = u64_param(params, "subscription_id")?;
                let subscriptions = self
                    .subscriptions
                    .lock()
                    .map_err(|_| JsonRpcAdapterError::StateUnavailable)?;
                let subscription = subscriptions
                    .get(&id)
                    .ok_or(JsonRpcAdapterError::UnknownSubscription(id))?;
                let delta = match subscription.try_recv() {
                    Ok(delta) => Some(delta),
                    Err(std::sync::mpsc::TryRecvError::Empty) => None,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        return Err(JsonRpcAdapterError::UnknownSubscription(id));
                    }
                };
                Ok(json!({"delta": delta, "report": subscription.report()}))
            }
            "neume/unsubscribe" => {
                let version = version_param(params)?;
                let id = u64_param(params, "subscription_id")?;
                let adapter_removed = self
                    .subscriptions
                    .lock()
                    .map_err(|_| JsonRpcAdapterError::StateUnavailable)?
                    .remove(&id)
                    .is_some();
                let port_removed = self.port.unsubscribe(version, id)?;
                Ok(json!({"removed": adapter_removed || port_removed}))
            }
            other => Err(JsonRpcAdapterError::MethodNotFound(other.to_owned())),
        }
    }

    fn query(&self, params: &Value) -> Result<Value, JsonRpcAdapterError> {
        let version = version_param(params)?;
        let query = params
            .get("query")
            .and_then(Value::as_str)
            .ok_or_else(|| JsonRpcAdapterError::InvalidParams("query is required".to_owned()))?;
        match query {
            "snapshot" => Ok(snapshot_json(&self.port.snapshot(version)?)),
            "capabilities" => Ok(serde_json::to_value(self.port.capabilities())
                .expect("application capabilities serialize")),
            "diagnostics" => Ok(serde_json::to_value(self.port.diagnostics(version)?)
                .expect("application diagnostics serialize")),
            "document" => Ok(serde_json::to_value(self.port.document(version)?)
                .expect("application document snapshot serializes")),
            "document_text" => {
                let read = params.get("read").cloned().ok_or_else(|| {
                    JsonRpcAdapterError::InvalidParams("document read is required".to_owned())
                })?;
                let read = serde_json::from_value::<ApplicationDocumentRead>(read)
                    .map_err(|error| JsonRpcAdapterError::InvalidParams(error.to_string()))?;
                Ok(
                    serde_json::to_value(self.port.document_text(version, read)?)
                        .expect("application document chunk serializes"),
                )
            }
            "endpoints" => {
                let endpoint = self.port.endpoint_snapshot(version)?;
                Ok(json!({
                    "revision": endpoint.revision(),
                    "namespace": endpoint.namespace()
                }))
            }
            "deltas" => {
                let after_revision = u64_param(params, "after_revision")?;
                Ok(
                    serde_json::to_value(self.port.deltas_after(version, after_revision)?)
                        .expect("application deltas serialize"),
                )
            }
            other => Err(JsonRpcAdapterError::InvalidParams(format!(
                "unknown query `{other}`"
            ))),
        }
    }
}

fn validate_request(request: &Value) -> Result<(&str, &Value), JsonRpcAdapterError> {
    let object = request
        .as_object()
        .ok_or(JsonRpcAdapterError::InvalidRequest)?;
    if object.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Err(JsonRpcAdapterError::InvalidRequest);
    }
    let method = object
        .get("method")
        .and_then(Value::as_str)
        .ok_or(JsonRpcAdapterError::InvalidRequest)?;
    Ok((method, object.get("params").unwrap_or(&Value::Null)))
}

fn version_param(params: &Value) -> Result<ProtocolVersion, JsonRpcAdapterError> {
    serde_json::from_value(
        params
            .get("version")
            .cloned()
            .ok_or_else(|| JsonRpcAdapterError::InvalidParams("version is required".to_owned()))?,
    )
    .map_err(|error| JsonRpcAdapterError::InvalidParams(error.to_string()))
}

fn u64_param(params: &Value, name: &str) -> Result<u64, JsonRpcAdapterError> {
    params.get(name).and_then(Value::as_u64).ok_or_else(|| {
        JsonRpcAdapterError::InvalidParams(format!("{name} must be an unsigned integer"))
    })
}

fn snapshot_json(snapshot: &crate::ApplicationSnapshot) -> Value {
    let loaded = snapshot.loaded.as_ref().map(|loaded| {
        json!({
            "label": loaded.label,
            "source_sha256": loaded.source_sha256,
            "inspection": loaded.inspection
        })
    });
    json!({
        "protocol_version": APPLICATION_PROTOCOL_VERSION,
        "revision": snapshot.revision,
        "registry": snapshot.registry,
        "registry_revision": snapshot.registry_revision,
        "loaded": loaded,
        "runtime": runtime_snapshot_json(&snapshot.runtime),
        "endpoint_revision": snapshot.endpoint_revision,
        "diagnostics": snapshot.diagnostics
    })
}

fn runtime_snapshot_json(snapshot: &neume_live::RuntimeSnapshot) -> Value {
    json!({
        "playing": snapshot.playing,
        "transport_tick": snapshot.transport_tick,
        "bpm": snapshot.bpm,
        "active_ramp": snapshot.active_ramp.map(|ramp| json!({
            "target_bpm": ramp.target_bpm,
            "ticks_remaining": ramp.ticks_remaining
        })),
        "voice_count": snapshot.voice_count,
        "peak_l": snapshot.peak_l,
        "peak_r": snapshot.peak_r,
        "block_count": snapshot.block_count,
        "audio_dropouts": snapshot.audio_dropouts,
        "audio_cpu_load": snapshot.audio_cpu_load,
        "schedule_swap_overflow_count": snapshot.schedule_swap_overflow_count,
        "track_count": snapshot.track_count,
        "tracks_playing": snapshot.tracks_playing,
        "master_lufs_momentary": snapshot.master_lufs_momentary,
        "master_lufs_short_term": snapshot.master_lufs_short_term,
        "master_lufs_integrated": snapshot.master_lufs_integrated,
        "master_true_peak_l": snapshot.master_true_peak_l,
        "master_true_peak_r": snapshot.master_true_peak_r,
        "master_spectrum": snapshot.master_spectrum.as_deref().map(spectrum_json),
        "track_lufs_short_term": snapshot.track_lufs_short_term,
        "track_true_peak": snapshot.track_true_peak,
        "track_spectrum": snapshot.track_spectrum.iter().map(|frame| {
            frame.as_deref().map(spectrum_json)
        }).collect::<Vec<_>>()
    })
}

fn spectrum_json(frame: &neume_dsp::SpectrumFrame) -> Value {
    json!({
        "bins": frame.bins,
        "sample_rate": frame.sample_rate,
        "fft_size": frame.fft_size,
        "weighting": format!("{:?}", frame.weighting).to_ascii_lowercase()
    })
}

/// JSON-RPC edge failure.
#[derive(Debug, thiserror::Error)]
pub enum JsonRpcAdapterError {
    /// Bearer policy was empty or padded.
    #[error("local bearer policy must be nonempty and trimmed")]
    InvalidBearerPolicy,
    /// Nonlocal transport origins are outside this adapter's authority.
    #[error("remote clients are rejected by the local application adapter")]
    RemoteClientRejected,
    /// The supplied local bearer did not match exactly.
    #[error("local application authentication failed")]
    Unauthorized,
    /// Request did not satisfy JSON-RPC 2.0 shape.
    #[error("invalid JSON-RPC 2.0 request")]
    InvalidRequest,
    /// Method parameters were absent or malformed.
    #[error("invalid parameters: {0}")]
    InvalidParams(String),
    /// Method is not part of this application protocol.
    #[error("method not found: {0}")]
    MethodNotFound(String),
    /// Subscription identity is absent from this adapter instance.
    #[error("unknown subscription {0}")]
    UnknownSubscription(u64),
    /// Adapter subscription storage was poisoned.
    #[error("JSON-RPC adapter state is unavailable")]
    StateUnavailable,
    /// In-process application operation failed.
    #[error(transparent)]
    Application(#[from] ApplicationError),
}

impl JsonRpcAdapterError {
    const fn code(&self) -> i32 {
        match self {
            Self::InvalidRequest => -32600,
            Self::MethodNotFound(_) => -32601,
            Self::InvalidParams(_) => -32602,
            Self::Unauthorized | Self::RemoteClientRejected => -32001,
            Self::InvalidBearerPolicy | Self::StateUnavailable => -32603,
            Self::UnknownSubscription(_) => -32004,
            Self::Application(_) => -32020,
        }
    }

    fn revision_data(&self) -> Option<Value> {
        let Self::Application(error) = self else {
            return None;
        };
        if let Some(revision) = error.current_document_revision() {
            return Some(json!({"current_document_revision": revision}));
        }
        error
            .current_revision()
            .map(|revision| json!({"current_revision": revision}))
    }
}
