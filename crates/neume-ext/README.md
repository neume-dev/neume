# neume-ext

`neume-ext` hosts sandboxed WebAssembly component extensions for Neume pattern
transforms.

> **Status:** Neume is prerelease. The component ABI may change without
> compatibility layers.

## Purpose

Use this crate to load third-party transforms without granting them filesystem,
network, clock, or ambient-randomness access.

## Highlights

- Component manifests for transforms and generators.
- Deterministic versioned event and argument encoding.
- Fresh fuel-metered Wasmtime stores for every call.
- No host imports.
- Output validation before events return to Neume.

## Use

Extensions are loaded through the host API and verified with:

```sh
cargo test -p neume-ext
```

## Boundaries

Extensions operate on materialized patterns. They cannot bypass package
contracts, structural validation, or runtime safety boundaries.

## Documentation

See the [transform catalogue](../../book/src/reference/transforms.md) and the
[crate map](../../book/src/reference/crate-map.md).
