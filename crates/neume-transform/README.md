# neume-transform

`neume-transform` defines typed structural transformation terms and immutable
execution traces.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate to describe what a structural transformation means, which
sorts it accepts and produces, and how its execution is explained.

## Highlights

- Qualified sorts and checked transform signatures.
- Free typed terms for primitives, composition, products, and alternatives.
- Execution classes for structural, analytical, realization, and materialized
  work.
- Lawful structural focus and stable derivation traces.

## Use

Packages register declarations and handlers against this common vocabulary:

```sh
cargo test -p neume-transform
```

## Boundaries

The crate owns declarations and traces, not tradition-specific operations.
One-way event-list transforms remain in `neume-pattern-transform`.

## Documentation

See [Typed transform terms](../../book/src/explanation/typed-transform-terms.md)
and [Transforms and optics](../../book/src/explanation/semantics/06-transforms-and-optics.md).
