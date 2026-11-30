//! Authenticated dispatch of decoded JSON-RPC requests.

use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

use crate::{
    ApplicationCommandEnvelope, ApplicationError, ApplicationNegotiationRequest,
    ApplicationQueryEnvelope, ApplicationRuntimeBoundary, ApplicationSubscription,
    ApplicationSubscriptionId, ApplicationSubscriptionRequest, ApplicationSubscriptionUpdate,
    LiveApplicationPort,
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

/// Maximum UTF-8 bytes in a string request identity.
pub const MAX_JSON_RPC_ID_BYTES: usize = 256;

const MAX_ERROR_MESSAGE_BYTES: usize = 4096;

/// How an authenticated connection receives subscription updates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubscriptionDelivery {
    /// A client polls updates on a synchronous request/response transport.
    Pull,
    /// The transport sends JSON-RPC notifications whenever its writer is ready.
    Push,
}

/// Opens authenticated, connection-local dispatchers on the application port.
pub struct JsonRpcApplicationDispatcher<'a, R: ApplicationRuntimeBoundary> {
    port: &'a LiveApplicationPort<R>,
    auth: LocalAuthPolicy,
}

impl<'a, R: ApplicationRuntimeBoundary> JsonRpcApplicationDispatcher<'a, R> {
    /// Share the application port and its local authentication policy.
    #[must_use]
    pub const fn new(port: &'a LiveApplicationPort<R>, auth: LocalAuthPolicy) -> Self {
        Self { port, auth }
    }

    /// Authenticate once, before decoding any application request.
    pub fn connect(
        &self,
        context: LocalRequestContext<'_>,
        delivery: SubscriptionDelivery,
    ) -> Result<JsonRpcApplicationConnection<'a, R>, JsonRpcAdapterError> {
        self.auth.authorize(context)?;
        Ok(JsonRpcApplicationConnection {
            port: self.port,
            delivery,
            subscription: None,
            closed: false,
        })
    }
}

/// One authenticated connection owning at most one application subscription.
pub struct JsonRpcApplicationConnection<'a, R: ApplicationRuntimeBoundary> {
    port: &'a LiveApplicationPort<R>,
    delivery: SubscriptionDelivery,
    subscription: Option<ApplicationSubscription>,
    closed: bool,
}

impl<R: ApplicationRuntimeBoundary> JsonRpcApplicationConnection<'_, R> {
    /// Validate and handle one decoded JSON-RPC request.
    ///
    /// Notifications execute without a reply. A closed connection ignores
    /// subsequent requests. The connection does no transport I/O.
    pub fn handle(&mut self, request: &Value) -> Option<Value> {
        if self.closed {
            return None;
        }
        let (id, method, params) = match validate_request(request) {
            Ok(valid) => valid,
            Err(error) => return Some(error_reply(&Value::Null, &error)),
        };
        let result = self.dispatch(method, params);
        id.map(|id| match result {
            Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
            Err(error) => error_reply(id, &error),
        })
    }

    /// Pull at most one ready notification without waiting on a writer.
    ///
    /// The transport calls this when its writer can accept another message.
    /// A resync notification terminates that subscription and releases its slot.
    pub fn next_notification(&mut self) -> Result<Option<Value>, JsonRpcAdapterError> {
        if self.closed || self.delivery != SubscriptionDelivery::Push {
            return Ok(None);
        }
        let Some(subscription_id) = self.subscription.as_ref().map(ApplicationSubscription::id)
        else {
            return Ok(None);
        };
        Ok(match self.poll_update(subscription_id)? {
            ApplicationSubscriptionUpdate::Change { delta } => Some(json!({
                "jsonrpc": "2.0", "method": "neume/change", "params": { "subscription_id": subscription_id, "delta": delta }
            })),
            ApplicationSubscriptionUpdate::ResyncRequired { dropped_updates } => Some(json!({
                "jsonrpc": "2.0", "method": "neume/resync_required", "params": { "subscription_id": subscription_id, "dropped_updates": dropped_updates }
            })),
            ApplicationSubscriptionUpdate::Pending {} => None,
        })
    }

    /// Release the connection's subscription and refuse subsequent requests.
    pub fn close(&mut self) {
        self.subscription = None;
        self.closed = true;
    }

    fn dispatch(&mut self, method: &str, params: &Value) -> Result<Value, JsonRpcAdapterError> {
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
                LiveApplicationPort::<R>::require_version(request.version)?;
                if self.subscription.is_some() {
                    return Err(JsonRpcAdapterError::SubscriptionAlreadyActive);
                }
                match self.port.subscribe(request) {
                    Ok(subscription) => {
                        let id = subscription.id();
                        self.subscription = Some(subscription);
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
            "neume/poll" if self.delivery == SubscriptionDelivery::Pull => {
                let request: ApplicationSubscriptionId = decode(params)?;
                LiveApplicationPort::<R>::require_version(request.version)?;
                encode(self.poll_update(request.subscription_id)?)
            }
            "neume/unsubscribe" => {
                let request: ApplicationSubscriptionId = decode(params)?;
                LiveApplicationPort::<R>::require_version(request.version)?;
                let removed = self
                    .subscription
                    .as_ref()
                    .is_some_and(|subscription| subscription.id() == request.subscription_id);
                if removed {
                    self.subscription = None;
                }
                Ok(json!({"removed": removed}))
            }
            other => Err(JsonRpcAdapterError::MethodNotFound(other.to_owned())),
        }
    }

    fn poll_update(
        &mut self,
        subscription_id: u64,
    ) -> Result<ApplicationSubscriptionUpdate, JsonRpcAdapterError> {
        let subscription = self
            .subscription
            .as_ref()
            .filter(|subscription| subscription.id() == subscription_id)
            .ok_or(JsonRpcAdapterError::UnknownSubscription(subscription_id))?;
        self.port.refresh()?;
        let update = subscription.next_update();
        if matches!(
            &update,
            ApplicationSubscriptionUpdate::ResyncRequired { .. }
        ) {
            self.subscription = None;
        }
        Ok(update)
    }
}

pub(crate) fn error_reply(id: &Value, error: &JsonRpcAdapterError) -> Value {
    let mut message = error.to_string();
    if message.len() > MAX_ERROR_MESSAGE_BYTES {
        let end = message.floor_char_boundary(MAX_ERROR_MESSAGE_BYTES);
        message.truncate(end);
    }
    json!({
        "jsonrpc": "2.0", "id": id,
        "error": { "code": error.code(), "message": message, "data": error.data() }
    })
}

fn decode<T: DeserializeOwned>(params: &Value) -> Result<T, JsonRpcAdapterError> {
    T::deserialize(params).map_err(|error| JsonRpcAdapterError::InvalidParams(error.to_string()))
}

fn encode(value: impl Serialize) -> Result<Value, JsonRpcAdapterError> {
    serde_json::to_value(value).map_err(|_| JsonRpcAdapterError::Encoding)
}

fn validate_request(
    request: &Value,
) -> Result<(Option<&Value>, &str, &Value), JsonRpcAdapterError> {
    let object = request
        .as_object()
        .ok_or(JsonRpcAdapterError::InvalidRequest)?;
    if object.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Err(JsonRpcAdapterError::InvalidRequest);
    }
    let id = object.get("id");
    if id.is_some_and(|id| match id {
        Value::Null | Value::Number(_) => false,
        Value::String(id) => id.len() > MAX_JSON_RPC_ID_BYTES,
        _ => true,
    }) {
        return Err(JsonRpcAdapterError::InvalidRequest);
    }
    let method = object
        .get("method")
        .and_then(Value::as_str)
        .ok_or(JsonRpcAdapterError::InvalidRequest)?;
    let params = object.get("params");
    if params.is_some_and(|params| !params.is_object() && !params.is_array()) {
        return Err(JsonRpcAdapterError::InvalidRequest);
    }
    Ok((id, method, params.unwrap_or(&Value::Null)))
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
    /// Transport body was not valid JSON.
    #[error("request contains invalid JSON")]
    ParseError,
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
    /// A connection already has its application subscription.
    #[error("connection already has an application subscription")]
    SubscriptionAlreadyActive,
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
            Self::ParseError => -32700,
            Self::InvalidRequest => -32600,
            Self::MethodNotFound(_) => -32601,
            Self::InvalidParams(_) => -32602,
            Self::Unauthorized | Self::RemoteClientRejected => -32001,
            Self::InvalidBearerPolicy | Self::Encoding => -32603,
            Self::UnknownSubscription(_) | Self::SubscriptionAlreadyActive => -32004,
            Self::Application(_) => -32020,
        }
    }

    fn data(&self) -> Value {
        let kind = match self {
            Self::InvalidBearerPolicy => "invalid_bearer_policy",
            Self::RemoteClientRejected => "remote_client_rejected",
            Self::Unauthorized => "unauthorized",
            Self::ParseError => "parse_error",
            Self::InvalidRequest => "invalid_request",
            Self::InvalidParams(_) => "invalid_params",
            Self::MethodNotFound(_) => "method_not_found",
            Self::UnknownSubscription(_) => "unknown_subscription",
            Self::SubscriptionAlreadyActive => "subscription_already_active",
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
