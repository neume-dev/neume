# neume-devices

`neume-devices` describes external music hardware as composable, validated
device profiles.

> **Status:** Neume is prerelease. Public APIs and profile formats may change
> without compatibility layers.

## Purpose

Use this crate to resolve detected hardware into typed port roles, channel
layouts, controller mappings, and musical capabilities.

## Highlights

- USB, MIDI-port, and universal-device-inquiry identity.
- Named input and output roles.
- Channel layouts and CC tables.
- Capability projection for bends, tuning, polyphony, and related features.
- Default-mediated profile composition.

## Use

Load built-in profiles or register local profile directories:

```sh
cargo test -p neume-devices
```

## Boundaries

Profiles are pure data and composition logic. Device discovery and I/O belong
to `neume-rt`; musical realization consumes projected capabilities.

## Documentation

See [Register a device](../../book/src/how-to/register-device.md) and the
[device-profile reference](../../book/src/reference/device-profiles.md).
