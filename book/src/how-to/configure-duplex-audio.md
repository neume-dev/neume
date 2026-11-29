# Configure duplex audio clocks

Use this guide when live playback needs audio input as well as output. The
profile must declare the physical clock relationship before Neume opens either
stream.

## Inspect persistent device identities

```sh
cargo run --release -p neume-cli -- play --list-devices --json
```

Copy `backend` and `backend_device_id` from the input and output entries. Do
not copy display names. A display name can change or identify more than one
device.

## Use one duplex device

When input and output belong to the same interface, give both endpoint
requests the same persistent identity and sample rate, then declare:

```toml
schema_version = 3
id = "studio"

[clock]
mode = "shared_device"
```

Start from [`studio.example.toml`](https://github.com/neume-dev/neume/blob/main/examples/audio/studio.example.toml)
for a complete profile. Neume rejects `shared_device` if either identity or
rate differs.

## Use separate input and output devices

Start from the independent-device fixture:

```sh
cp examples/audio/split-clock.example.toml my-audio.toml
```

Replace both device identities with values from your catalog. Keep the clock
section explicit:

```toml
[clock]
mode = "independent_bounded"
capacity_frames = 4096
target_fill_frames = 2048
max_correction_ppm = 2000
proportional_gain_ppm = 4000
```

The bridge adapts input to the output transport clock. The queue is fixed in
size, so this policy cannot grow memory or postpone an overflow indefinitely.

## Run and inspect the bridge

```sh
cargo run --release -p neume-cli -- --verbose play composition.neu \
  --audio-profile my-audio.toml
```

Startup prints `independent_devices`, capacity, target fill, and correction
limit. The verbose status adds current queue fill and correction in parts per
million.

Let the session run for several minutes before recording an important take.
Healthy devices settle near the target. Brief movement is normal. Investigate
these persistent conditions:

- fill remains close to zero or capacity;
- correction remains pinned at its positive or negative limit;
- bridge overrun or underrun counts continue increasing;
- callback jitter rises when other applications start using the devices.

Increase target fill only when measured callback jitter requires more
headroom. A deeper target adds input monitoring and recording latency. Do not
use bridge capacity to disguise a wrong device identity or an unsupported
rate.

## Calibrate a physical loopback

Connect a selected output to a selected input, or enable a hardware loopback
route. A controller can drive `RoundTripCalibrator`, emit its probe through the
output path, feed captured samples to the detector, then call
`LiveRuntime::publish_round_trip_calibration` with the completed median.

Do not report a round trip from requested buffer sizes alone. Without a routed
probe, Neume exposes separate measured input and output estimates and leaves
the physical round trip absent.

## See also

- [Audio profiles](../reference/audio-profiles.md)
- [Audio clock domains](../explanation/audio-clock-domains.md)
- [Record audio input as a clip](record-audio-input.md)
