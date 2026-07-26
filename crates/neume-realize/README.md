# neume-realize

`neume-realize` turns abstract musical structure into deterministic,
provenance-complete materialization plans.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate to generate candidates, enforce hard feasibility, compare soft
costs, select a global path, and retain how concrete material relates to its
abstract sources.

## Highlights

- Typed realization requests, policies, assignments, and diagnostics.
- Bounded candidate generation and exact deterministic ranking.
- Global path optimization and live-horizon replacement.
- One-to-one, one-to-many, many-to-one, and partial correspondences.
- Complete derivation and output provenance.
- One `RealizationInspection` carrier for ranked auditions, hard rejections,
  manual anchors, frozen-prefix state, selected provenance, and plan identity.
- Strict Panproto schema and verified native persistence for event-bearing
  materialization plans.
- Shared decoded plans for playback, rendering, export, highlighting, and
  history.

## Use

Applications normally obtain policies and generators from a package registry:

```sh
cargo test -p neume-realize
```

## Boundaries

The engine is theory-neutral. Packages define candidate meaning, constraints,
costs, and materializers; the engine enforces the shared protocol.

## Documentation

See [The realization boundary](../../book/src/explanation/realization-boundary.md)
and the [structural-system reference](../../book/src/reference/structural-system.md).
