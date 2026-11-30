//! Application adapters for bounded Content-Length streams and WebSocket messages.

use std::io::{self, BufReader, Read, Write};

use serde_json::Value;

use crate::ApplicationRuntimeBoundary;
use crate::jsonrpc::{
    JsonRpcAdapterError, JsonRpcApplicationConnection, JsonRpcApplicationDispatcher,
    LocalRequestContext, SubscriptionDelivery, error_reply,
};

/// Maximum JSON payload bytes accepted per stdio frame or WebSocket message.
pub const MAX_APPLICATION_MESSAGE_BYTES: usize = neume_jsonrpc::DEFAULT_MAX_MESSAGE_BYTES;

const MAX_WEBSOCKET_CONTROL_BYTES: usize = 125;
const WEBSOCKET_PROTOCOL_ERROR: u16 = 1002;
const WEBSOCKET_UNSUPPORTED_DATA: u16 = 1003;
const WEBSOCKET_BAD_TEXT: u16 = 1007;
const WEBSOCKET_MESSAGE_TOO_BIG: u16 = 1009;
const WEBSOCKET_INTERNAL_ERROR: u16 = 1011;

/// Serve one authenticated connection over bounded Content-Length stdio.
///
/// Read and write errors end this connection and release its subscription.
/// A correctly framed payload containing invalid JSON receives a parse
/// error and the adapter proceeds to the next frame. Subscription updates
/// are read through `neume/poll` on this synchronous transport.
pub fn serve_stdio<R: ApplicationRuntimeBoundary>(
    dispatcher: &JsonRpcApplicationDispatcher<'_, R>,
    input: impl Read,
    mut output: impl Write,
    context: LocalRequestContext<'_>,
) -> io::Result<()> {
    let mut connection = dispatcher
        .connect(context, SubscriptionDelivery::Pull)
        .map_err(|error| io::Error::new(io::ErrorKind::PermissionDenied, error))?;
    let mut input = BufReader::new(input);
    while let Some(payload) =
        neume_jsonrpc::read_payload(&mut input, MAX_APPLICATION_MESSAGE_BYTES)?
    {
        if let Some(reply) = dispatch_payload(&mut connection, &payload) {
            neume_jsonrpc::write_message(&mut output, &reply)?;
        }
    }
    Ok(())
}

fn dispatch_payload<R: ApplicationRuntimeBoundary>(
    connection: &mut JsonRpcApplicationConnection<'_, R>,
    payload: &[u8],
) -> Option<Value> {
    match serde_json::from_slice(payload) {
        Ok(request) => connection.handle(&request),
        Err(_) => Some(error_reply(&Value::Null, &JsonRpcAdapterError::ParseError)),
    }
}

/// Complete messages or control events decoded by the established WebSocket host.
///
/// The host applies RFC 6455 handshake, masking, and fragment assembly before
/// calling the adapter. Text events hold the entire reassembled message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WebSocketInput<'a> {
    /// UTF-8 byte payload of one complete text message.
    Text(&'a [u8]),
    /// A binary message, which is outside the text-only application protocol.
    Binary,
    /// Control payload requiring an identical pong payload.
    Ping(&'a [u8]),
    /// Peer heartbeat response.
    Pong(&'a [u8]),
    /// Close event with the validated peer status code, when present.
    Close(Option<u16>),
}

/// One message the established WebSocket host should send.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WebSocketOutput {
    /// UTF-8 JSON-RPC response or pushed subscription notification.
    Text(String),
    /// Pong echoing the complete ping payload.
    Pong(Vec<u8>),
    /// Close the connection with the given optional status code.
    Close(Option<u16>),
}

/// Text-only adapter for one authenticated WebSocket connection.
///
/// Socket I/O and writer readiness belong to the caller. The adapter keeps
/// its notifications in the application port's bounded subscription and
/// yields one message at a time after the host can send it.
pub struct WebSocketApplicationConnection<'a, R: ApplicationRuntimeBoundary> {
    connection: Option<JsonRpcApplicationConnection<'a, R>>,
}

impl<'a, R: ApplicationRuntimeBoundary> WebSocketApplicationConnection<'a, R> {
    /// Authenticate the local peer before processing its messages.
    pub fn connect(
        dispatcher: &JsonRpcApplicationDispatcher<'a, R>,
        context: LocalRequestContext<'_>,
    ) -> Result<Self, JsonRpcAdapterError> {
        Ok(Self {
            connection: Some(dispatcher.connect(context, SubscriptionDelivery::Push)?),
        })
    }

    /// Process one complete incoming message or control event.
    #[must_use]
    pub fn receive(&mut self, message: WebSocketInput<'_>) -> Option<WebSocketOutput> {
        let connection = self.connection.as_mut()?;
        match message {
            WebSocketInput::Text(payload) => {
                if payload.len() > MAX_APPLICATION_MESSAGE_BYTES {
                    return Some(self.close(Some(WEBSOCKET_MESSAGE_TOO_BIG)));
                }
                if std::str::from_utf8(payload).is_err() {
                    return Some(self.close(Some(WEBSOCKET_BAD_TEXT)));
                }
                dispatch_payload(connection, payload).map(|reply| self.encode_text(&reply))
            }
            WebSocketInput::Binary => Some(self.close(Some(WEBSOCKET_UNSUPPORTED_DATA))),
            WebSocketInput::Ping(payload) if payload.len() <= MAX_WEBSOCKET_CONTROL_BYTES => {
                Some(WebSocketOutput::Pong(payload.to_vec()))
            }
            WebSocketInput::Pong(payload) if payload.len() <= MAX_WEBSOCKET_CONTROL_BYTES => None,
            WebSocketInput::Ping(_) | WebSocketInput::Pong(_) => {
                Some(self.close(Some(WEBSOCKET_PROTOCOL_ERROR)))
            }
            WebSocketInput::Close(code) => Some(self.close(code)),
        }
    }

    /// Produce at most one queued notification when the transport can write it.
    ///
    /// Call this again when the writer is ready. A slow writer leaves unread
    /// changes in the bounded subscriber queue. Any loss produces one
    /// `neume/resync_required` notification and releases the subscription.
    #[must_use]
    pub fn next_outgoing(&mut self) -> Option<WebSocketOutput> {
        match self.connection.as_mut()?.next_notification() {
            Ok(notification) => notification.map(|value| self.encode_text(&value)),
            Err(_) => Some(self.close(Some(WEBSOCKET_INTERNAL_ERROR))),
        }
    }

    /// Release the subscription immediately after EOF or writer failure.
    pub fn disconnect(&mut self) {
        self.connection = None;
    }

    fn close(&mut self, code: Option<u16>) -> WebSocketOutput {
        self.disconnect();
        WebSocketOutput::Close(code)
    }

    fn encode_text(&mut self, value: &Value) -> WebSocketOutput {
        match serde_json::to_string(value) {
            Ok(text) if text.len() <= MAX_APPLICATION_MESSAGE_BYTES => WebSocketOutput::Text(text),
            _ => self.close(Some(WEBSOCKET_INTERNAL_ERROR)),
        }
    }
}
