# neume-bus

`neume-bus` models routing as typed wiring diagrams with checked substitution.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate to build and validate open MIDI, OSC, CV, audio, or custom
routing graphs before runtime resources are connected.

## Highlights

- Typed `PortKind`, `Port`, and `TypedBus` values.
- Series, parallel, sink, and open-hole routing forms.
- `TypedBusOperad` with per-color identities and profile-checked substitution.
- Bounded exhaustive colored-operad law checks.
- Separate validation for internal junction compatibility.

## Use

Applications normally receive typed buses from the DSL or session builder:

```sh
cargo test -p neume-bus
```

## Boundaries

This crate validates routing shape. Device discovery, audio processing, MIDI
I/O, and live-session mutation belong to runtime crates.

## Documentation

See [Bus targets and routing](../../book/src/reference/bus-targets.md) and the
[crate map](../../book/src/reference/crate-map.md).
