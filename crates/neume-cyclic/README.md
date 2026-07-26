# neume-cyclic

`neume-cyclic` is Neume's opt-in package for pointed cycles, cyclic
hierarchies, and complementary ensemble roles.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate when musical time is organized around a cycle and its internal
punctuation rather than being reduced to an undifferentiated bar grid.

## Highlights

- Pointed `CycleForm` integration and nested cycle hierarchy.
- Complementary and interlocking role assignment.
- Density changes constrained by role coverage and cycle completeness.
- Package registration without chord, scale, or Western voice-leading
  assumptions.

## Use

Run the complete example and package tests:

```sh
cargo run -p neume-cyclic --example cycle_flower
cargo test -p neume-cyclic --all-targets
```

## Boundaries

The package supplies theory-neutral cyclic mechanics. Particular gamelan and
interlocking traditions require additional vocabulary and authority.

## Documentation

See the [cyclic interlocking tutorial](../../book/src/tutorials/16-cyclic-interlocking/index.md)
and [Representing traditions](../../book/src/explanation/representing-traditions.md).
