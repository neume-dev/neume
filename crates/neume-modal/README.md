# neume-modal

`neume-modal` is Neume's opt-in package family for directional melodic and
modal frameworks.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate to preserve poles, register bands, characteristic gestures,
direction-dependent carriers, phrase routes, and cadences before realization.

## Highlights

- Theory-neutral directional framework carriers.
- Explicit melodic routes and gesture relations.
- Package registrations for supported modal traditions.
- Diagnostics that distinguish structural direction from scale membership.

## Use

The directional Yaman tutorial demonstrates the intended workflow:

```sh
cargo test -p neume-modal
```

## Boundaries

A framework is not flattened into a generated scale walk. Intonation,
authority, and tradition-specific limits remain explicit.

## Documentation

See the [directional Yaman tutorial](../../book/src/tutorials/15-directional-yaman/index.md)
and [Representing traditions](../../book/src/explanation/representing-traditions.md).
