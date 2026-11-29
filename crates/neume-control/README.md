# neume-control

`neume-control` defines Neume's generation-2 live application protocol.

Construct `LiveApplicationPort` with an application composition root,
a runtime boundary, an audio catalog, and the shared endpoint publication.
Negotiate `APPLICATION_PROTOCOL_VERSION` to discover the port's supported
families, views, and limits. Use `ApplicationQueryEnvelope` for bounded
owner projections and `ApplicationCommandEnvelope` for mutations checked
against the application revision and the relevant owner revision.

Document commands load and edit source. Runtime receipts separate compiled
source from the revision that reached the audio callback. Transport commands
admit play and stop. Endpoint commands validate values against a pinned
namespace. Applications can subscribe to a finite change stream and
resynchronize from owner views after a gap.

`JsonRpcApplicationAdapter` uses these same request types over caller-provided
streams. It authenticates local requests and uses the shared Content-Length
framing. The caller owns transport and connection lifetime.

See the [application control reference](../../book/src/reference/application-control.md)
for request shapes, owner revisions, and error handling.
