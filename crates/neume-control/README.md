# neume-control

`neume-control` defines Neume's high-level live application boundary.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate to control and inspect one live application through revisioned
commands, queries, and bounded subscriptions.

## Highlights

- Source load and edit through the existing application composition root.
- Revision-checked play, stop, and mapped endpoint writes.
- Owner-backed structure, candidate, derivation, provenance, and runtime
  health projections.
- Runtime-receipt-gated source publication.
- Finite retained deltas and per-client subscription queues with drop reports.
- Locally authenticated JSON-RPC translation over shared framing.

## Use

Construct `LiveApplicationPort` with one application root, runtime boundary,
audio catalog, and existing endpoint publication. Negotiate
`APPLICATION_PROTOCOL_VERSION`, read a snapshot, then submit each
`ApplicationCommandEnvelope` with that snapshot's exact revision.

`JsonRpcApplicationAdapter` is caller-driven. Its `serve` method operates on
streams supplied by the host and does not bind a socket or start a daemon.
Clients release a subscription explicitly through `neume/unsubscribe`.

## Boundaries

This crate owns application orchestration and optimistic revision
preconditions only. `neume-app` retains package-aware scheduling,
`neume-live` retains sessions and runtime operations, and `neume-realize`
retains structural identities. Protocol adapters never serialize the
runtime's callback command enum.

## Documentation

See the [crate map](../../book/src/reference/crate-map.md) and the
[application port source](src/application.rs).
