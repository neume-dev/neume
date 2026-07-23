# Register a device profile

To make an external piece of hardware reachable as a `bus : device 'NAME'` target, register its profile.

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

Place the TOML file under `devices/` in the workspace root; the CLI / TUI loads every `*.toml` it finds at startup.

Programmatic registration in a Rust integration:

```rust
use neume_devices::{DeviceRegistry, profile_from_toml};

let toml_text = std::fs::read_to_string("devices/elektron.digitakt_ii.toml")?;
let profile = profile_from_toml("elektron/digitakt_ii", &toml_text)?;
let mut registry = DeviceRegistry::new();
registry.register(profile);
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
- Implementation: [`crates/neume-devices/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-devices).
