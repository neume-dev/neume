# Add a device profile

A device profile is a typed record describing one external MIDI device: USB identity, port roles, channel layout, firmware-bounded CC tables, optional LED palette and CV pairings, and a `refines` chain.

## 1. Author the TOML

```toml
description = "My example controller"

[identity]
vendor_name = "Example"
model_name  = "Controller One"
vendor_id   = 0x1234
product_ids = [0x0001]

[ports]
[[ports.role]]
kind      = "midi"
name_glob = "Example Controller"
direction = "duplex"

[[capabilities]]
firmware_min = [0, 0, 0, 0]
cc = [
  { param = "filter_cutoff",    cc = 74, value_range = [0, 127] },
  { param = "filter_resonance", cc = 71, value_range = [0, 127] },
]
```

Required: `description`, `[identity]` (at least `vendor_name`, `model_name`), one or more `[[ports.role]]`, one or more `[[capabilities]]`. Optional: `udi_family`, `udi_family_member`, `[channel_layout]`, `[led_palette]`, `[[cv_pairings]]`.

## 2. Register

```rust
use neume_devices::{profile_from_toml, register_device};

let source = std::fs::read_to_string("my_device.toml")?;
let profile = profile_from_toml("example/controller_one", &source)?;
register_device(profile);
```

Convention for the registry name: `vendor/model`. Registry is process-global.

For a tree of profiles, use `neume_devices::load_profiles_from_dir(&path)`.

## 3. Refine

```toml
description = "Example Controller (Pro firmware)"
refines = ["example/controller_one"]

[identity]
vendor_name = "Example"
model_name  = "Controller One Pro"
product_ids = [0x0002]
```

`compose_profile("example/controller_one_pro")` walks the `refines` closure, folds left-to-right under right-takes-precedence, and returns the flattened profile.

## 4. Resolve

```rust
use neume_devices::{DeviceDescriptors, resolve_profile};

let profile = resolve_profile(&DeviceDescriptors {
    port_name: Some("Example Controller MIDI 1"),
    vid_pid:   Some((0x1234, 0x0001)),
    udi_reply: None,
});
```

Match order: VID/PID, then UDI family/member, then port-name substring, then `generic` fallback. Resolution is total.

## 5. Capabilities at a firmware

```rust
use neume_devices::{resolve_capabilities, parse_universal_device_inquiry};

let info = parse_universal_device_inquiry(&udi_bytes)?;
let v = info.firmware_version;
if let Some(caps) = resolve_capabilities(&profile.capabilities,
    [u32::from(v[0]), u32::from(v[1]), u32::from(v[2]), u32::from(v[3])])
{
    for binding in &caps.cc {
        println!("{} -> CC {:?}", binding.param, binding.cc);
    }
}
```

Overlapping capability windows: the one with the highest `firmware_min` that still includes the version wins.

## See also

- [Device taxonomy](../explanation/devices.md)
- [Devices chapter](../explanation/semantics/08-devices.md)
