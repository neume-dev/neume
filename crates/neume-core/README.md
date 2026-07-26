# neume-core

`neume-core` provides the immutable event and time-domain values shared by the
entire Neume workspace.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate for representation-independent musical timelines and for the
concrete MIDI event type used at Neume's materialization boundary.

## Highlights

- Generic `Pattern<E>`, `Voice<E>`, `Section<E>`, `Composition<E>`, and
  `Album<E>` carriers.
- Validated ticks, meters, timeline segments, source spans, and stable event
  identities.
- Concrete `MidiEvent`, annotated event, pitch-bend, decoration, and control
  values.
- Target-independent `PitchGesture` curves with stable identity, validated
  capabilities, explicit approximation, and realization evidence.
- Panproto schemas and migrations for core event and timeline carriers.

## Use

Most callers construct values through the DSL or a structural package. Rust
consumers can work with the carriers directly and verify the crate with:

```sh
cargo test -p neume-core
```

## Boundaries

This crate owns data and pure transformations. It does not parse `.neu`,
choose a musical theory, perform realization search, or run audio I/O.

## Documentation

See [Patterns and events](../../book/src/explanation/semantics/05-patterns.md),
[continuous pitch gestures](../../book/src/reference/pitch-gestures.md), and
the [crate map](../../book/src/reference/crate-map.md).
