# neume-engine

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Turn musical ticks and prepared note or control events into frame positions
and ordered blocks. Native live and offline playback use the same engine
primitives for timing, clip playback, built-in audio, and insert and send
effects.

## Highlights

- A shared transport and tempo map with meter, tempo steps, and ramps.
- Bounded real-time event admission and sub-block scheduling.
- Click synthesis, clip playback, and conversion of signals into MIDI events.
- Independent built-in instruments, per-channel synth buffers, and sample
  offsets for routed synth events.
- Authored insert chains with prepared state transfer and automatable send
  effects.
- Group membership resolution for VCA controls and submix ownership.

## Use

```sh
cargo test -p neume-engine
cargo check -p neume-engine --target wasm32-unknown-unknown
```

## Boundaries

The host supplies frame counts, sample rates, and buffers. Authored tracks,
sends, groups, and stem selection enter through
[`neume-live`](../neume-live). Device discovery, operating-system audio, MIDI
and OSC I/O, and plugin hosting belong to [`neume-rt`](../neume-rt/README.md).

## Documentation

See [Scheduling and real-time safety](../../book/src/explanation/scheduling-and-rt-safety.md)
and the [crate map](../../book/src/reference/crate-map.md).
