## Add a device profile

A *device profile* is a typed record describing one external piece of MIDI hardware: its USB identity, its MIDI port roles, its per-track channel layout, its firmware-version-bounded CC tables, optionally an LED palette and paired CV outputs, and a `refines` chain that lets a leaf profile inherit a vendor-wide base.

This recipe walks through authoring a profile, registering it, and resolving a connected port name to it via the `neume_devices` library.

### 1. Author the TOML

A profile is one TOML file. Save the following as `my_device.toml`:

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
  { param = "filter_cutoff",   cc = 74, value_range = [0, 127] },
  { param = "filter_resonance", cc = 71, value_range = [0, 127] },
]
```

Required keys: `description` (free-form), `[identity]` (with at minimum `vendor_name` and `model_name`), `[[ports.role]]` (one or more), and at least one `[[capabilities]]` block. Optional fields include `udi_family` / `udi_family_member` (for UDI-based resolution), `[channel_layout]`, `[led_palette]`, and `[[cv_pairings]]`. The full schema lives in [`neume_devices::profile`](../reference/api/neume_devices/profile/index.html).

### 2. Load and register from Rust

```rust
use neume_devices::{profile_from_toml, register_device};

let source = std::fs::read_to_string("my_device.toml")?;
let profile = profile_from_toml("example/controller_one", &source)?;
register_device(profile);
```

The first argument to `profile_from_toml` is the registry name; the convention is `vendor/model` slash-separated. The registry is process-global; once registered, the profile is visible to every consumer in the address space.

If you have a directory tree of profiles instead of a single file, use `neume_devices::load_profiles_from_dir(&path)` to walk the tree and register each `*.toml` file under its slash-separated path.

### 3. Refine an existing profile

To share a common base across several leaf profiles, declare `refines`:

```toml
description = "Example Controller (Pro firmware)"
refines = ["example/controller_one"]

[identity]
vendor_name = "Example"
model_name  = "Controller One Pro"
product_ids = [0x0002]
```

When you call `neume_devices::compose_profile("example/controller_one_pro")` the registry walks the `refines` closure, pushes the chain out left-to-right under the right-takes-precedence colimit rule, and returns the fully-flattened profile. The leaf's `product_ids` override the base's; everything else (port roles, channel layout, capabilities) flows through unchanged unless the leaf overrides it.

### 4. Resolve a connected device

The runtime side gets three signals about each detected MIDI port: a port-name string, an optional `(vendor_id, product_id)` pair from the platform USB descriptor, and optional raw Universal Device Inquiry reply bytes from a SysEx handshake. Pass them to `resolve_profile`:

```rust
use neume_devices::{DeviceDescriptors, resolve_profile};

let profile = resolve_profile(&DeviceDescriptors {
    port_name: Some("Example Controller MIDI 1"),
    vid_pid:   Some((0x1234, 0x0001)),
    udi_reply: None,
});

println!("resolved: {}", profile.name);
```

Resolution is total: when no signal matches, `resolve_profile` returns the catch-all `generic` profile rather than raising. The match order is VID/PID exact match first, then UDI family/family-member, then port-name substring match against the profile's port roles, and only then the fallback.

### 5. Project capabilities at a firmware

Each profile carries one or more `CapabilitySet` blocks bounded by `[firmware_min, firmware_max]` windows. Once the runtime knows the device's firmware version (typically from a parsed UDI reply), pick the active set:

```rust
use neume_devices::{resolve_capabilities, parse_universal_device_inquiry};

let info = parse_universal_device_inquiry(&udi_bytes)?;
let firmware = info.firmware_version;
if let Some(caps) = resolve_capabilities(&profile.capabilities, [
    u32::from(firmware[0]),
    u32::from(firmware[1]),
    u32::from(firmware[2]),
    u32::from(firmware[3]),
]) {
    for binding in &caps.cc {
        println!("{} -> CC {:?}", binding.param, binding.cc);
    }
}
```

Several capability blocks may overlap; `resolve_capabilities` returns the one with the highest (narrowest) `firmware_min` that still includes the version, so a leaf firmware band wins over a base-wide unbounded band.

### Where to next

- The [device taxonomy explanation](../explanation/devices.md) page covers why profiles are shaped the way they are.
- The denotational [devices chapter](../explanation/semantics/08-devices.md) describes the natural-transformation algebra that ties surfaces, mappings, and devices together.
