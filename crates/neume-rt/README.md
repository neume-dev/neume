# neume-rt

`neume-rt` connects the portable [engine](../neume-engine/README.md) to
native I/O and plugin hosts.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate to move already prepared events and control messages through
audio blocks with bounded callback work.

## Highlights

- Sample-accurate audio and MIDI dispatch with Link clock support.
- Native audio playback and recording.
- Explicit shared or independent duplex clock plans, bounded input adaptation,
  measured drift, callback latency telemetry, and physical loopback primitives.
- Control-thread audio recovery coordination with explicit fault, probe,
  exact-reopen, approved same-shape change, stale-data drain, and gap-report
  states.
- Authorized, rate-limited OSC input and bounded OSC output workers.
- CLAP and VST3 discovery, hosting, parameters, bounded opaque native state,
  MIDI input, and native windows.
- Fixed-capacity callback data paths and source-boundary safety tests.

## Use

Applications normally use `neume-live` rather than assembling the low-level
runtime directly:

```sh
cargo test -p neume-rt
```

On macOS you can verify an installed CLAP plugin's embedded editor without
showing a window. Set `NEUME_TEST_CLAP_PATH` to the bundle path and
`NEUME_TEST_CLAP_PLUGIN_ID` to the plugin ID, then run:

```sh
cargo run --locked -p neume-rt --example clap_gui_preflight
```

## Boundaries

Parsing, package resolution, realization search, schema work, plugin loading,
and file I/O stay off the audio callback.

The recovery coordinator records callback faults through bounded state and
moves device enumeration, configuration comparison, stream preparation, and
restart to an application control thread. It does not silently choose a new
device or approve changed stream facts.

## Documentation

See [Scheduling and real-time safety](../../book/src/explanation/scheduling-and-rt-safety.md)
and [audio clock domains](../../book/src/explanation/audio-clock-domains.md),
plus the [audio profile](../../book/src/reference/audio-profiles.md),
[OSC control input](../../book/src/reference/osc-control-input.md), and
[crate map](../../book/src/reference/crate-map.md) references. To supply the
optional GPL-2.0-or-later Link implementation, follow the
[separate provider workflow](../../book/src/how-to/sync-ableton-link.md).
