# Register a device profile

Give Neume a device profile when you want to refer to a particular
piece of hardware in a score. We'll use the profile's path as the
hardware identity and give the instance a shorter name in the source.

## Author the profile

Profiles are TOML files. Create one under your workspace (or under the project's `devices/` directory):

```toml
description = "Elektron Digitakt II drum machine"

[identity]
vendor_name  = "Elektron"
model_name   = "Digitakt II"
vendor_id    = 5689
product_ids  = [16, 17]

[ports]
[[ports.role]]
kind       = "midi"
name_glob  = "Digitakt II MIDI"
direction  = "duplex"

[channel_layout]
auto_channel_default = 15
per_track = [
  { track = 1, channel = 0 },
  { track = 2, channel = 1 },
  { track = 3, channel = 2 },
]

[[capabilities]]
firmware_min = [0, 0, 0, 0]
cc = [
  { param = "filter_freq", cc = 70, value_range = [0, 127] },
]
```

The full schema lives in [Reference: device profiles](../reference/device-profiles.md).

## Register at startup

Save the example as `devices/elektron/digitakt_ii.toml`. With
`neume play`, put `devices/` next to the `.neu` file. The TUI
looks for `devices/` under its working directory when it starts
a runtime. The path inside that directory becomes the profile name.

Programmatic registration in a Rust integration:

```rust,ignore
{{#include ../../../crates/neume-book-tests/tests/snippets.rs:register_device}}
```

## Use in `.neu`

```neume
device dt2 = elektron.digitakt_ii { channel=1 }
bus dt_out : device 'dt2'

voice kick on dt_out = "bd ~ bd ~"
```

The `{ channel=1 }` override block tweaks one field of the profile for this instance.

## See also

- [Reference: device profiles](../reference/device-profiles.md)
- [Reference: bus targets (`device`)](../reference/bus-targets.md#device)
- Implementation: [`crates/neume-devices/`](https://github.com/neume-dev/neume/tree/main/crates/neume-devices).
