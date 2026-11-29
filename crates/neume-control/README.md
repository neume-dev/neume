# neume-control

`neume-control` defines Neume's generation-2 live application protocol.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Control and inspect one running Neume application through revisioned commands,
bounded queries, and connection-local subscriptions.

## Highlights

- Document edits pinned to an exact draft with separate compiled and sounding revisions.
- Playback commands and endpoint writes checked against owner revisions.
- Source replacement published when the runtime callback confirms it.
- Bounded subscriptions with catch-up and terminal resynchronization.

## Use

Construct `LiveApplicationPort` with an application composition root,
a runtime boundary, an audio catalog, and the shared endpoint publication.
Negotiate `APPLICATION_PROTOCOL_VERSION` to discover the port's supported
families, views, and limits. Use `ApplicationQueryEnvelope` for bounded
owner projections and `ApplicationCommandEnvelope` for mutations checked
against the application revision and the relevant owner revision.

`JsonRpcApplicationDispatcher` authenticates each connection and handles
decoded requests. Use `serve_stdio` for bounded Content-Length streams or
`WebSocketApplicationConnection` for text messages from an established
WebSocket transport. WebSocket subscriptions push bounded change notifications
when the transport writer is ready.

## Boundaries

The application composition root owns scheduling. `neume-live` owns sessions,
transport, and endpoint operations. The transport host owns WebSocket
handshakes, framing, and connection I/O.

## Documentation

See the [application control reference](../../book/src/reference/application-control.md)
for request shapes, owner revisions, and error handling.
