# Device profiles

A *device profile* describes a piece of external hardware: USB identity, MIDI port roles, channel layout, CC table, capabilities. Profiles live in TOML files and compose by pushout (the same colimit mechanism as genres).

The schema is defined in [`crates/neume-devices/src/profile.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-devices/src/profile.rs).

## TOML schema

```toml
[device]
name = "elektron.digitakt_ii"
description = "Elektron Digitakt II drum machine"

[device.usb]
vendor_name = "Elektron"
model_name = "Digitakt II"
vendor_id = 5689
product_ids = [16, 17]
udi_family = 26
udi_family_member = 3

[[device.ports]]
kind = "daw"
name_glob = "Digitakt II"
direction = "duplex"

[[device.ports]]
kind = "midi"
name_glob = "Digitakt II MIDI"
direction = "duplex"

[device.channels]
auto_channel_default = 16
per_track = [
  { track = 1, channel = 1 },
  { track = 2, channel = 2 },
  # ...
]

[[device.cc]]
param = "filter_freq"
cc = 70

[[device.cc]]
param = "filter_resonance"
cc = 71

[device.capabilities]
poly = 8
voices_per_track = 1
supports_nrpn = true
supports_program_change = true
supports_song_position = true
```

## Loading profiles

```text
neume <subcommand>
```

Profiles in the workspace's `devices/` directory load automatically on startup. Programmatically:

```rust
use neume_devices::{load_profiles_from_dir, register_device};

load_profiles_from_dir("./devices")?;
```

Or one at a time:

```rust
let profile = profile_from_toml(&toml_text)?;
register_device(profile);
```

## DSL surface

A `device` declaration binds a profile to a name:

```neume
device dt = elektron.digitakt_ii { channel=1 }
device dt2 = elektron.digitakt_ii { channel=2 }
```

The `{ KEY=VAL, ... }` block overrides specific profile fields for this instance. A bus then targets the device:

```neume
bus dt_out : device 'elektron.digitakt_ii'
```

The bus's events flow through the profile's port + CC mapping. Pitched events become note messages; `param` mappings on the bus become CC sends.

## Profile composition

Two profiles compose via pushout:

```rust
let combined = compose_profiles(&base, &override)?;
```

The base profile's bindings are taken; the override's bindings replace conflicting fields (right-takes-precedence). Used to add a per-firmware-version patch to a stock device profile.

## UDI (Universal Device Inquiry)

Devices that respond to the MIDI Universal Device Inquiry sysex (`F0 7E 7F 06 01 F7`) report their identity in the reply. The functions

```rust
universal_device_inquiry_request() -> Vec<u8>
parse_universal_device_inquiry(reply: &[u8]) -> Result<UDIInfo, UdiError>
```

let the engine auto-probe a connected device on startup. The `UDIInfo` carries vendor id, family code, family-member code, and software revision; matching these against the profile registry's USB identity fields resolves the device's profile automatically.

## Built-in profiles

The workspace's `devices/` directory ships profiles for:

- Elektron Digitakt, Digitakt II, Digitone, Digitone II, Analog Rytm
- Novation Launchpad Pro, Launchkey Mk3
- Arturia BeatStep Pro, KeyStep Pro, Drumbrute Impact
- Akai MPK261, MPK Mini Mk3
- Ableton Push 2
- Behringer BCR2000

Plus a `generic` fallback. New profiles are PRs to the `devices/` directory.

## See also

- [Reference: bus targets (device)](./bus-targets.md#device)
- [Reference: declarations (device)](./declarations.md#device)
- [How-to: register a device profile](../how-to/register-device.md)
- Implementation: [`crates/neume-devices/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-devices).
