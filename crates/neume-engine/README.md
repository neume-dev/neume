# neume-engine

`neume-engine` puts scheduled musical events on an audio frame timeline and
renders them in blocks.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

When a note begins partway through the next output block, the tempo map
gives its frame position. The scheduler keeps the note at its offset
within that block. Live and offline playback share these primitives for instruments,
clips, click, inserts, sends, and groups.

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

If you supply render batches from a host, `RenderTimeline` checks that the
batches cover consecutive frames and identifies the active generation for
each render span. The AudioWorklet test target exercises frame admission
and sound production over that boundary.

```console
cargo test -p neume-engine --example audio_worklet
```

[Frame timeline](src/frame_timeline.rs) · [Worklet example](examples/audio_worklet.rs)

## Boundaries

The host supplies buffers, rate, and frame count. `neume-live` supplies
tracks, sends, group routing, and stem selection. `neume-rt` opens native audio,
MIDI and OSC endpoints and hosts plugins.

## Documentation

See [Scheduling and real-time safety](../../book/src/explanation/scheduling-and-rt-safety.md)
and the [crate map](../../book/src/reference/crate-map.md).

[MIT license](../../LICENSE)
