# Device profiles

A *device profile* describes a piece of external hardware: USB identity, MIDI port roles, channel layout, CC table, capabilities. Profiles live in TOML files and compose by pushout (the same colimit mechanism as genres).

The schema is defined in [`crates/neume-devices/src/profile.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-devices/src/profile.rs).

## TOML schema

```toml
description = "Elektron Digitakt II drum machine"
refines = ["elektron/_base"]

[identity]
vendor_name = "Elektron"
model_name = "Digitakt II"
vendor_id = 5689
product_ids = [16, 17]
udi_family = 26
udi_family_member = 3

[ports]
[[ports.role]]
kind = "midi"
name_glob = "Digitakt II MIDI"
direction = "duplex"

[channel_layout]
auto_channel_default = 15
per_track = [
  { track = 1, channel = 0 },
  { track = 2, channel = 1 },
  # ...
]

[[capabilities]]
firmware_min = [0, 0, 0, 0]
cc = [
  { param = "filter_freq", cc = 70, value_range = [0, 127] },
  { param = "filter_resonance", cc = 71, value_range = [0, 127] },
]
```

Registry names come from paths relative to the profile directory, so
`devices/elektron/digitakt_ii.toml` is registered as
`elektron/digitakt_ii`. Stored channels are zero-based; DSL `channel`
overrides remain the familiar one-based MIDI values.

## Loading profiles

```text
neume <subcommand>
```

Profiles in the workspace's `devices/` directory load automatically on startup. Programmatically:

```rust
use neume_devices::DeviceRegistry;

let mut registry = DeviceRegistry::new();
registry.load_dir(std::path::Path::new("./devices"))?;
```

Or one at a time:

```rust
let profile = profile_from_toml("elektron/digitakt_ii", &toml_text)?;
registry.register(profile);
```

## DSL surface

A `device` declaration binds a profile to a name:

```neume
device dt = elektron.digitakt_ii { channel=1 }
device dt2 = elektron.digitakt_ii { channel=2 }
```

The `{ KEY=VAL, ... }` block overrides specific profile fields for this instance. A bus then targets the device:

```neume
bus dt_out : device 'dt'
```

At runtime startup the named profile composes its `refines` chain, selects a compatible output or duplex port role, and applies the declaration's `channel` override or the profile's default channel layout. The resulting route uses the existing external-MIDI sink. A device used as a `route` source similarly selects an input or duplex role.

## Profile composition

Two profiles compose via pushout:

```rust
let combined = compose_profiles(&base, &override_profile, "combined", None)?;
```

The base profile's bindings are taken; the override's bindings replace conflicting fields (right-takes-precedence). Used to add a per-firmware-version patch to a stock device profile.

## UDI (Universal Device Inquiry)

Devices that respond to the MIDI Universal Device Inquiry sysex (`F0 7E 7F 06 01 F7`) report their identity in the reply. The functions

```rust
universal_device_inquiry_request() -> Vec<u8>
parse_universal_device_inquiry(reply: &[u8]) -> Result<UDIInfo, UdiError>
```

parse and identify a reply. The `UDIInfo` carries vendor id, family code, family-member code, and software revision; callers can pass those descriptors to `resolve_profile` to select the matching profile. Explicit DSL device declarations resolve their named profile directly.

## Built-in profiles

The `neume-devices` test fixtures include representative Elektron,
Novation, and generic profiles. Projects can supply any number of
profiles under their own `devices/` directory.

## See also

- [Reference: bus targets (device)](./bus-targets.md#device)
- [Reference: declarations (device)](./declarations.md#device)
- [How-to: register a device profile](../how-to/register-device.md)
- Implementation: [`crates/neume-devices/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-devices).
