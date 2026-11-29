# neume-panproto

`neume-panproto` is the strict structural interchange boundary between Neume's
native generalized music values and Panproto.

> **Status:** Neume is prerelease. Public APIs and wire schemas may change
> without compatibility layers.

## Purpose

Use this crate when structural identities, contexts, diagrams, regions,
analyses, transforms, realization evidence, or package contracts must cross a
schema, history, query, or migration boundary.

## Highlights

- Exact schemas and codecs for all generalized structural families.
- Kind-tagged stable identities and canonical numeric encodings.
- Strict rejection of missing, extra, malformed, or type-confused fields.
- Round-trip harness and structural coverage inventory.
- One upstream Panproto tag for cross-crate type identity.

## Use

The current workspace pin is `v0.78.0`:

```sh
cargo test -p neume-panproto
cargo clippy -p neume-panproto --all-targets --no-deps -- -D warnings
```

## Boundaries

This crate owns generalized structural codecs, not every Panproto use in the
workspace. Core schemas, DSL denotation, history, foreign bridges, effects,
and ologs retain their purpose-specific integrations. Panproto work never runs
in the audio callback.

## Documentation

See [Why Panproto?](../../book/src/explanation/why-panproto.md) and the
[structural-system reference](../../book/src/reference/structural-system.md).
