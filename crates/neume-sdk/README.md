# neume-sdk

> **Status:** Neume is prerelease. The native C ABI is versioned with its
> prepared render contract.

## Purpose

Render a prepared Neume schedule in a host's audio callback. The host supplies
the output buffers and advances its sample clock.

## Highlights

- Bounded admission of ordered NEUB note and built-in synth parameter records.
- Named tuning for notes that keep their owner keys.
- Explicit frame coverage, generation changes, and epoch recovery.
- A portable C decoder and fixtures with source, schedule, and role evidence.

## Use

Build the static library from the workspace, then include `neume_sdk.h` in
your host. Create and configure the renderer and admit packets on the control
side. Give the audio callback two disjoint buffers and its next absolute
frame. The shared examples show the same schedule at 44.1 and 48 kHz.

```sh
cargo build --locked -p neume-sdk --lib
examples/integrations/shared/check.sh
```

## Boundaries

Neume's application owns source edits and semantically checked schedules.
The host serializes access to the renderer. The prepared preview scope
describes the selected notes, parameters, tuning, and omitted processing.

## Documentation

See the [C header](include/neume_sdk.h), the [shared fixture guide](../../examples/integrations/shared/README.md),
and the [integration reference](../../book/src/reference/integration-contracts.md).
