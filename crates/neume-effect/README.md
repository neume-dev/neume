# neume-effect

`neume-effect` provides Neume's typed effect vocabulary, free terms, and
composable handlers.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate to describe effectful language operations without hard-wiring
their interpretation into the DSL.

## Highlights

- Nine shared effect families covering scheduling, transformation, bridges,
  schemas, kernels, and related services.
- Sequential free `Term<R>` values.
- Handler composition with domain-specific result types.
- Explicit distinction between unhandled effects and handler failures.

## Use

Applications compose handlers at their control boundary:

```sh
cargo test -p neume-effect
```

## Boundaries

This is an algebraic-effect layer, not the audio DSP system. Audio effects live
in `neume-dsp`.

## Documentation

See [Effect terms and handlers](../../book/src/explanation/effect-monad.md) and
the [effect-family reference](../../book/src/reference/effect-families.md).
