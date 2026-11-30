# Register a device profile

A *device profile* describes a piece of hardware that a score can use. It
names the ports and gives the hardware's controls names you can use in the
source. I'll use an Elektron Digitakt II and put the profile in the same
workspace as the score.

## Author the profile

Save this as `devices/elektron/digitakt_ii.toml`. The `name_glob` is the
operating-system port name to match. Run `neume midi list-outputs` to see how
your machine spells it.

```toml
description = "Elektron Digitakt II drum machine"

[identity]
vendor_name = "Elektron"
model_name = "Digitakt II"
vendor_id = 5689
product_ids = [16, 17]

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
  { track = 3, channel = 2 },
]

[[capabilities]]
firmware_min = [0, 0, 0, 0]
cc = [
  { param = "filter_freq", cc = 70, value_range = [0, 127] },
]
```

## Register at startup

For `neume play`, put `devices/` beside the `.neu` file. For the TUI, start
it in the directory that contains `devices/`. The relative path under that
directory supplies the name `elektron.digitakt_ii`. A Rust integration can
register the same profile directly.

```rust,ignore
{{#include ../../../crates/neume-book-tests/tests/snippets.rs:register_device}}
```

## Use in `.neu`

The `device` line gives the profile instance a short name, `dt2`. The bus
uses that instance to send notes. Here I'm overriding the instance's channel
so the score can choose the track it plays.

```neume
device dt2 = elektron.digitakt_ii { channel=1 }
bus dt_out : device 'dt2'

voice kick on dt_out = "bd ~ bd ~"
```

Start playback and check that the intended track receives two kicks. If Neume
can't find the profile, check which directory it scanned. If the profile
loads but the instrument stays quiet, check the port name and the hardware's
receive channel. [Device profiles](../reference/device-profiles.md) ·
[Device bus targets](../reference/bus-targets.md#device)
