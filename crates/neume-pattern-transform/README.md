# neume-pattern-transform

`neume-pattern-transform` provides typed, one-way transformations over
materialized Neume patterns.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate for event-level timing, velocity, density, pitch, and phrasing
operations after musical material has become a `Pattern<MidiEvent>`.

## Highlights

- Humanize, swing, strip, fade, accent, ghost, grace, approach, and phrase
  transforms.
- Groove, push/pull, vinyl drift, density, glide, and dynamic curves.
- Typed arguments and a deterministic transform context.
- Registry-backed dispatch shared by the DSL, extensions, and tooling.

## Use

Browse the live catalogue and run the crate tests:

```sh
cargo run -p neume-cli -- transforms list
cargo test -p neume-pattern-transform
```

## Boundaries

These transforms are intentionally one-way and materialized. Typed structural
terms and lawful optics live in `neume-transform`.

## Documentation

See the [transform catalogue](../../book/src/reference/transforms.md) and
[Apply transforms](../../book/src/how-to/apply-transforms.md).
