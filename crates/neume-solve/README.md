# neume-solve

`neume-solve` provides finite-domain constraint solving for partially
specified musical scores.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate when a score contains finite-domain holes that must satisfy a
set of reusable propagators before becoming a concrete pattern.

## Highlights

- Pattern templates with fixed values and finite-domain holes.
- Deterministic propagation, search, and solution enumeration.
- Anytime control and refinement-chain support.
- Model evidence for declared constraint theories.

## Use

The crate is surface-independent and can be tested directly:

```sh
cargo test -p neume-solve
cargo run -p neume-cli -- parse examples/solve.neu
```

## Boundaries

This solver handles finite domains. Global musical realization policy,
correspondence, and provenance belong to `neume-realize`.

## Documentation

See the [generative surfaces reference](../../book/src/reference/generative-surfaces.md)
and the [crate map](../../book/src/reference/crate-map.md).
