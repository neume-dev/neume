# Register a device profile

To make an external piece of hardware reachable as a `bus : device 'NAME'` target, register its profile.

## Author the profile

Profiles are TOML files. Create one under your workspace (or under the project's `devices/` directory):

```toml
[device]
name = "elektron.digitakt_ii"
description = "Elektron Digitakt II drum machine"

[device.usb]
vendor_name  = "Elektron"
model_name   = "Digitakt II"
vendor_id    = 5689
product_ids  = [16, 17]

[[device.ports]]
kind       = "midi"
name_glob  = "Digitakt II MIDI"
direction  = "duplex"

[device.channels]
auto_channel_default = 16
per_track = [
  { track = 1, channel = 1 },
  { track = 2, channel = 2 },
  { track = 3, channel = 3 },
]

[[device.cc]]
param = "filter_freq"
cc = 70

[device.capabilities]
poly = 8
supports_nrpn = true
```

The full schema lives in [Reference: device profiles](../reference/device-profiles.md).

## Register at startup

Place the TOML file under `devices/` in the workspace root; the CLI / TUI loads every `*.toml` it finds at startup.

Programmatic registration in a Rust integration:

```rust
use neume_devices::{profile_from_toml, register_device};

let toml_text = std::fs::read_to_string("devices/elektron.digitakt_ii.toml")?;
let profile   = profile_from_toml(&toml_text)?;
register_device(profile);
```

## Use in `.neu`

```neume
device dt2 = elektron.digitakt_ii { channel=1 }
bus dt_out : device 'elektron.digitakt_ii'

voice kick on dt_out = "bd ~ bd ~"
```

The `{ channel=1 }` override block tweaks one field of the profile for this instance.

## See also

- [Reference: device profiles](../reference/device-profiles.md)
- [Reference: bus targets (`device`)](../reference/bus-targets.md#device)
- Implementation: [`crates/neume-devices/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-devices).
