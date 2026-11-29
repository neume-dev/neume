# Application control

The *application port* gives a host revisioned access to one running Neume
application. A client can read the current source, apply an edit to an exact
revision, wait for the callback to adopt it, and then start playback.

Construct a `LiveApplicationPort` with the composition root, runtime boundary,
audio catalog, and endpoint publication. Negotiate application protocol `2.0`
before selecting operations. The negotiated response identifies the version,
command and query families, event channels, and resource limits. A client that
offers generation 1 alone receives `unsupported_protocol_version`.

## Commands and revisions

Every `ApplicationCommandEnvelope` carries the selected `version`, the
`expected_application_revision`, and a command with `family` and `request`.
Within `request`, `operation` selects the fields for that command.

| Family | Operation | Fields and revision requirements |
| --- | --- | --- |
| `document` | `open` | `label` for diagnostics and imports, and complete UTF-8 `source` |
| `document` | `replace` | `expected_document_revision` of the current draft and complete UTF-8 `source` |
| `document` | `apply_edits` | `expected_document_revision` of the current draft and a list of `edits` based on that exact source |
| `transport` | `play`, `stop` | The application revision in the envelope orders transport commands |
| `endpoint` | `write` | `expected_endpoint_revision`, the owner-defined `path`, and a typed `value` |

Open and edit compile a draft before trying to admit it to the runtime. When
the callback still owes a receipt, the command returns `pending` with the
application `revision` and the `document_revision` awaiting settlement.
The application rejects further mutations while the source load is pending.
Once the callback commits, the sounding document and endpoint namespace
become available at their new owner revisions.

Realization and audio capabilities advertise read-only views. Session, mixer,
built-in synth, plugin, MIDI, browser input, recording, project, sharing, and
export families advertise `unavailable` in this port.

## Read and edit source

The `document` view exposes the draft, compiled, and sounding revision
identities. The draft is the text the author is working on. The compiled
revision passed application compilation. The sounding revision reached the
callback. An invalid draft remains readable with its diagnostic location when
available. The prior compiled and sounding revisions remain readable.

A source edit expresses a half-open byte range with `start`, `end`, and
`replacement`. Equal endpoints insert at that byte. All ranges refer to the
unmodified draft, so a batch can be assembled in any order. The model accepts
up to 4 MiB of source and 4,096 edits in a batch. Invalid UTF-8 boundaries,
overlaps, and stale revisions leave the draft unchanged.

For `document_text`, request `source` as `draft`, `compiled`, or `sounding`,
the exact `document_revision`, a UTF-8 byte `offset`, and `limit_bytes` from
4 to 65,536. Read again at `next_offset` until the field is `null`. A newer
retained revision returns a stale document error, so one read sequence can
stay pinned to the same source.

## Queries and subscriptions

`ApplicationQueryEnvelope` selects one `view`, with `request` where the view
needs parameters. The result carries the projection's `view` and `data`.

| View | Owner and bounds |
| --- | --- |
| `application` | Current application revision, endpoint revision, and package registry identity |
| `document`, `document_text` | Source identities and revision-pinned UTF-8 chunks |
| `transport` | Play state, tick, and tempo. The view's revision is the application precondition for play and stop. |
| `audio` | Runtime block count, dropout count, stereo peaks, and callback CPU fraction |
| `endpoints` | Descriptors in canonical path order, pinned to the endpoint revision |
| `diagnostics` | Messages in publication order, pinned to the application revision |
| `realizations` | Selected realization projections pinned to the sounding document revision |
| `realization_details` | `derivation` or `provenance` for `realization_index`, with `page` pinned to the same sounding document revision |
| `changes` | Retained application changes after `after_revision` on channel `application` |

Paged reads take `expected_revision`, `offset`, and `limit`. The server returns
up to 64 records and 256 KiB of encoded record bytes, with the next record
index in `next_offset`. A record that cannot fit by itself returns
`projection_item_too_large`. `changes` takes `channel`, `after_revision`, and
`limit`. Continue after the last returned change's revision.

Use the `application` channel for subscriptions. The default retained history
holds 256 changes and each client queue holds 64. If a query or subscriber
returns `resync_required`, reread the owner views and subscribe after the new
application revision. Unsubscribe when the client is done.

## Local JSON-RPC adapter

`JsonRpcApplicationAdapter` serves streams supplied by a Rust host. The
transport classifies requests as local process, loopback, or remote and
supplies bearer credentials out of band. The adapter authenticates the two
local origins and rejects remote origins. Its stream helper uses bounded
Content-Length framing shared with the language server.

| Method | `params` fields |
| --- | --- |
| `neume/negotiate` | `versions`, an array of offered `{ "major": 2, "minor": 0 }` pairs |
| `neume/command` | `version`, `expected_application_revision`, and typed `command` |
| `neume/query` | `version` and typed `query` |
| `neume/subscribe` | `version`, `channel`, and `after_revision` |
| `neume/poll` | `version` and `subscription_id`. Returns `change`, `pending`, or `resync_required`. |
| `neume/unsubscribe` | `version` and `subscription_id` |

For example, reading the transport view uses the same fields as a Rust
`ApplicationQueryEnvelope`.

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "neume/query",
  "params": {
    "version": { "major": 2, "minor": 0 },
    "query": { "view": "transport" }
  }
}
```

Application errors include a stable `error.data.kind`. Stale-command errors
carry `current_application_revision`, `current_document_revision`, or
`current_endpoint_revision` for the owner whose precondition failed.

For mapped transport or mixer control, see the [OSC input edge](osc-control-input.md).
The [application port tests](https://github.com/neume-dev/neume/blob/main/crates/neume-control/tests/application_port.rs)
exercise negotiation, owner revisions, realization evidence, and resync.
