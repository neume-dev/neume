# neume-constraint

`neume-constraint` checks stable multi-voice rules over materialized Neume
patterns.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate to express hard or diagnostic relationships among simultaneous
and successive voices without coupling them to a genre registry or the DSL.

## Highlights

- Serializable rule sets with deterministic ordering.
- Range, spacing, crossing, parallel, hidden-motion, leap, displacement, and
  dissonance checks.
- Explicit EDO-aware interval handling.
- Stable violation records carrying voices, tick, rule index, and typed cause.

## Use

The `neume check` command is the user-facing entry point:

```sh
cargo run -p neume-cli -- check examples/small/voices/voice_simple.neu
cargo test -p neume-constraint
```

## Boundaries

The crate consumes scheduled voices. Package-specific rule families and
composer-facing names are registered elsewhere.

## Documentation

See the [`check` command reference](../../book/src/reference/cli.md#neume-check-file---rules-name)
and the [realization boundary](../../book/src/explanation/realization-boundary.md).
