# neume-steer

`neume-steer` performs deterministic objective-guided exploration of editable
Neume expressions.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate to search typed mutation sites in a voice body, schedule each
candidate through the ordinary DSL, and rank the result with registered
analyzers.

## Highlights

- Typed genomes and stable expression paths.
- Deterministic mutation strategies.
- Objective scoring through `neume-analysis`.
- Winners remain ordinary `neume_dsl::Expr` values that can be formatted back
  into editable source.

## Use

Explore the focused example and run the crate tests:

```sh
cargo run -p neume-cli -- parse examples/objective_contour.neu
cargo test -p neume-steer
```

## Boundaries

Steering explores composer-declared degrees of freedom. It does not silently
rewrite arbitrary source or replace package-owned realization policy.

## Documentation

See the [generative surfaces reference](../../book/src/reference/generative-surfaces.md)
and [Idiomatic source](../../book/src/how-to/write-idiomatic-source.md).
