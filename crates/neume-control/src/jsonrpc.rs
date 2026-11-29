//! Locally authenticated JSON-RPC adapter for the live application port.
//!
//! Framing is shared with the language server through `neume-jsonrpc`.
//! Authentication and method translation remain at this protocol edge.

use std::collections::BTreeMap;
use std::io::{self, BufReader, Read, Write};
use std::sync::Mutex;

use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

use crate::{
    ApplicationCommandEnvelope, ApplicationError, ApplicationNegotiationRequest,
    ApplicationQueryEnvelope, ApplicationRuntimeBoundary, ApplicationSubscription,
    ApplicationSubscriptionId, ApplicationSubscriptionRequest, LiveApplicationPort,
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
                    "data": error.data()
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
                let request: ApplicationNegotiationRequest = decode(params)?;
                encode(self.port.negotiate(&request.versions)?)
            }
            "neume/command" => {
                let request: ApplicationCommandEnvelope = decode(params)?;
                encode(self.port.execute(request)?)
            }
            "neume/query" => {
                let request: ApplicationQueryEnvelope = decode(params)?;
                encode(self.port.query(request)?)
            }
            "neume/subscribe" => {
                let request: ApplicationSubscriptionRequest = decode(params)?;
                let mut subscriptions = self
                    .subscriptions
                    .lock()
                    .map_err(|_| JsonRpcAdapterError::StateUnavailable)?;
                match self.port.subscribe(request) {
                    Ok(subscription) => {
                        let id = subscription.id();
                        subscriptions.insert(id, subscription);
                        Ok(
                            json!({"status": "subscribed", "subscription_id": id, "channel": request.channel}),
                        )
                    }
                    Err(ApplicationError::DeltaGap {
                        current,
                        oldest_available,
                        ..
                    }) => Ok(json!({
                        "status": "resync_required",
                        "current_revision": current,
                        "oldest_available": oldest_available,
                    })),
                    Err(error) => Err(error.into()),
                }
            }
            "neume/poll" => {
                let request: ApplicationSubscriptionId = decode(params)?;
                LiveApplicationPort::<R>::require_version(request.version)?;
                let subscriptions = self
                    .subscriptions
                    .lock()
                    .map_err(|_| JsonRpcAdapterError::StateUnavailable)?;
                let subscription = subscriptions.get(&request.subscription_id).ok_or(
                    JsonRpcAdapterError::UnknownSubscription(request.subscription_id),
                )?;
                self.port.refresh()?;
                encode(subscription.next_update())
            }
            "neume/unsubscribe" => {
                let request: ApplicationSubscriptionId = decode(params)?;
                LiveApplicationPort::<R>::require_version(request.version)?;
                let mut subscriptions = self
                    .subscriptions
                    .lock()
                    .map_err(|_| JsonRpcAdapterError::StateUnavailable)?;
                if !subscriptions.contains_key(&request.subscription_id) {
                    return Ok(json!({"removed": false}));
                }
                self.port.unsubscribe(request)?;
                subscriptions.remove(&request.subscription_id);
                Ok(json!({"removed": true}))
            }
            other => Err(JsonRpcAdapterError::MethodNotFound(other.to_owned())),
        }
    }
}

fn decode<T: DeserializeOwned>(params: &Value) -> Result<T, JsonRpcAdapterError> {
    T::deserialize(params).map_err(|error| JsonRpcAdapterError::InvalidParams(error.to_string()))
}

fn encode(value: impl Serialize) -> Result<Value, JsonRpcAdapterError> {
    serde_json::to_value(value).map_err(|_| JsonRpcAdapterError::Encoding)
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
    /// A typed application response failed to encode.
    #[error("application response could not be encoded")]
    Encoding,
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
            Self::InvalidBearerPolicy | Self::StateUnavailable | Self::Encoding => -32603,
            Self::UnknownSubscription(_) => -32004,
            Self::Application(_) => -32020,
        }
    }

    fn data(&self) -> Value {
        let kind = match self {
            Self::InvalidBearerPolicy => "invalid_bearer_policy",
            Self::RemoteClientRejected => "remote_client_rejected",
            Self::Unauthorized => "unauthorized",
            Self::InvalidRequest => "invalid_request",
            Self::InvalidParams(_) => "invalid_params",
            Self::MethodNotFound(_) => "method_not_found",
            Self::UnknownSubscription(_) => "unknown_subscription",
            Self::StateUnavailable => "state_unavailable",
            Self::Encoding => "response_encoding_failed",
            Self::Application(error) => error.kind(),
        };
        let mut data = json!({"kind": kind});
        if let Self::Application(error) = self {
            if let Some(revision) = error.current_revision() {
                data["current_application_revision"] = json!(revision);
            }
            if let Some(revision) = error.current_document_revision() {
                data["current_document_revision"] = json!(revision);
            }
            if let Some(revision) = error.current_endpoint_revision() {
                data["current_endpoint_revision"] = json!(revision);
            }
        }
        data
    }
}
