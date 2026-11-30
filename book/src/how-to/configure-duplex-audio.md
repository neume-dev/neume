# Configure duplex audio clocks

A *duplex* session records and plays audio at the same time. Its *audio
clock* determines how many samples a device produces or consumes each
second. If you use two interfaces, they can drift even when both report the
same sample rate. The audio profile tells Neume which clock relationship to
expect before it opens the streams.

## Inspect persistent device identities

```console
neume play --list-devices --json
```

Find your input and output in the catalog. Copy the `backend` and
`backend_device_id` for each stream. Those are the fields Neume matches on
reopen. The display name can change or be shared by several devices.

## Use one duplex device

If your microphone and speakers use the same interface, start from the
example profile and fill in the input and output settings. Set the same
persistent identity and sample rate for both and use this clock mode.

```toml
schema_version = 3
id = "studio"

[clock]
mode = "shared_device"
```

If Neume rejects `shared_device` at startup, check the requested identities
and rates in both streams against the catalog. [Example studio profile](https://github.com/neume-lang/neume/blob/main/examples/audio/studio.example.toml)

## Use separate input and output devices

Suppose you've got a USB microphone and a different interface for output.
Start with the profile below from a source checkout, then give each stream
its own identity. The `independent_bounded` clock mode lets Neume adjust
how it reads input to stay with the output clock.

```console
cp examples/audio/split-clock.example.toml my-audio.toml
```

```toml
[clock]
mode = "independent_bounded"
capacity_frames = 4096
target_fill_frames = 2048
max_correction_ppm = 2000
proportional_gain_ppm = 4000
```

The bridge keeps a fixed-size queue. The target says how many frames it aims
to keep ready to read. Increasing it gives callback jitter more room and adds
latency, so measure the current setup before changing it.

## Run and inspect the bridge

```console
neume --verbose play composition.neu --audio-profile my-audio.toml
```

With separate devices, startup prints `independent_devices`, the queue's
capacity and target fill, and its correction limit. The running status
also prints the current fill and correction in parts per million.

Let it run for a few minutes before recording a take. A working bridge tends
to settle near its target. If the fill sits near zero or capacity, correction
stays pinned at a limit, or the underrun or overrun count keeps rising, check
that the catalog still reports the selected devices and rates. If the problem
starts when another application opens a stream, compare the callback jitter
before and after that change.

## Calibrate a physical loopback

To measure round-trip latency, connect an output to an input or enable
hardware loopback. A Rust controller can emit a `RoundTripCalibrator` probe
through that route, feed it the captured samples, and publish the completed
median with `LiveRuntime::publish_round_trip_calibration`.

Without a routed probe, you'll see separate input and output estimates. The
physical round-trip measurement is absent. [Audio profiles](../reference/audio-profiles.md) ·
[Audio clock domains](../explanation/audio-clock-domains.md) ·
[Record a clip](record-audio-input.md)
