# neume-atproto

> **Status:** Neume is prerelease. The score-sharing Lexicons use a rehearsal
> namespace.

## Purpose

Give a reader an exact score revision to inspect, verify, or remix. A
composition can select a newer version while the earlier revision retains
its own AT URI and CID.

## Highlights

- Owner-backed structural projections validated against pinned Lexicons.
- Panproto identity and schema evolution checks for the declared projection.
- Exact source and artifact verification before import or reuse.

## Use

Run the workspace command to prepare a local draft. The integration guide
has a complete command for Cycle Flower and the follow-up verification.

```sh
cargo run --locked -p neume-atproto -- --help
```

## Boundaries

The crate reads Neume's document, package, and realization owners. The
separate integration client owns publication requests, authorization, and
repository transport.

## Documentation

See the [score sharing reference](../../book/src/reference/score-sharing.md)
and the [AT Protocol integration guide](../../integrations/atproto/README.md).
