# Application control

The *application port* lets a Rust host read and change one live Neume
application. Think of a client that reads the current composition, edits
its source, then asks to play it. Each operation goes through the same
scheduler and runtime used by the application.

## Commands and revisions

Construct a `LiveApplicationPort` with the composition root, runtime
boundary, audio catalog, and endpoint publication. Negotiate protocol
version 1.0, read a snapshot, and pass its revision as
`expected_revision` in the next `ApplicationCommandEnvelope`.

| Command | Payload and effect |
| --- | --- |
| `load_source` | Compile complete UTF-8 `source` with a `label` used by diagnostics and imports |
| `edit_source` | Replace the current draft with complete UTF-8 `source` and compile it |
| `apply_source_edits` | Apply nonoverlapping `edits` to one exact `document_revision` and compile the result |
| `play`, `stop` | Submit a bounded transport command |
| `write_mapped_endpoint` | Validate `path` and `value` against the current endpoint descriptors |

The source limit is 4 MiB. A stale revision is rejected. If a full
replacement needs an audio-boundary receipt, the result is `pending` at
the current revision. After the runtime confirms the replacement, a query
can see the accepted source and its new revision.

## Read and edit source

The document query exposes three identities. The draft is the text an
editor is working on. The compiled revision passed the compiler. The
sounding revision reached the callback. A failed edit preserves the
last compiled and sounding revisions and returns a diagnostic for the
draft.

An edit uses a `start` byte, an exclusive `end` byte, and
`replacement` text. An insertion has matching start and end bytes.
Every range in a batch refers to the same unmodified draft. Invalid
UTF-8 boundaries, overlaps, stale revisions, and batches larger than
4,096 edits fail without changing the draft.

To read text, supply `source` as `draft`, `compiled`, or `sounding`,
the exact `document_revision`, a UTF-8 byte `offset`, and a
`limit_bytes` from 4 to 65,536. Continue at `next_offset` until it is
absent. A request for a revision the application no longer retains
fails, so a chunked read cannot silently cross revisions.

## Queries and subscriptions

A snapshot includes the application revision, registry identity, loaded
composition, runtime health, endpoint revision, and diagnostics. The
loaded composition gives you owner-backed structure, candidate,
derivation, and provenance views.

Use `deltas_after` to catch up from a retained revision. The default
retention is 256 deltas. A revision older than retained history calls for
a fresh snapshot. Each subscriber has its own finite queue, with a
default capacity of 64. Check the drop counter and disconnect flag, and
unsubscribe explicitly when the client is done.

## Local JSON-RPC adapter

`JsonRpcApplicationAdapter` handles requests from transport streams
supplied by your Rust host. The transport classifies clients as local
process, loopback, or remote and supplies bearer credentials out of band.
The adapter rejects remote origins and requires an exact nonempty token
for the two local origin classes. The stream helper uses bounded
Content-Length framing shared with the language server.

| Method | Parameters |
| --- | --- |
| `neume/negotiate` | `versions`, an array of offered major/minor pairs |
| `neume/command` | `envelope`, with its negotiated version and current expected revision |
| `neume/query` | `version` and `query`, one of `snapshot`, `capabilities`, `diagnostics`, `document`, `document_text`, `endpoints`, or `deltas`. Deltas also take `after_revision`. Document text takes the source read fields in `read`. |
| `neume/subscribe` | `version` and `after_revision` |
| `neume/subscriptionNext` | `subscription_id`. Returns the next delta, if any, and the queue report. |
| `neume/unsubscribe` | `version` and `subscription_id` |

A host that needs mapped transport or mixer control can use the
[OSC input edge](osc-control-input.md). The
[application port tests](https://github.com/neume-dev/neume/blob/main/crates/neume-control/tests/application_port.rs)
exercise admission, stale-write rejection, runtime receipts, and slow subscribers.
