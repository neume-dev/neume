# neume-stoch

`neume-stoch` contains reproducible stochastic primitives for composition and
performance.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate when musical variation must be random-looking but repeatable
from an explicit seed path.

## Highlights

- Hierarchical `SeedPath` derivation.
- Exact probability-mass validation.
- Reproducible kernels and weighted transitions.
- Modular sieves and deterministic stochastic walks.

## Use

Callers pass seed paths explicitly rather than reading ambient randomness:

```sh
cargo test -p neume-stoch
```

## Boundaries

The crate supplies stochastic mechanics, not musical meaning. Packages and
callers decide what states, transitions, and probabilities represent.

## Documentation

See the [generative surfaces reference](../../book/src/reference/generative-surfaces.md)
and the [crate map](../../book/src/reference/crate-map.md).
