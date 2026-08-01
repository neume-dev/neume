# Audio clock domains

An audio sample rate is both a format and a physical clock. Two interfaces can
advertise 48,000 frames per second while their oscillators advance at slightly
different rates. Treating those devices as one clock creates a failure that is
slow enough to evade a short test and inevitable in a long performance.

## Why output is authoritative

Neume's transport advances inside the output callback. The output device asks
for a concrete number of frames, the transport advances by that number, and
the scheduler renders the corresponding tick interval. This makes output the
only useful frame authority for audible musical time.

Input has a different job. It reports frames that already arrived from a
physical source. An input callback cannot make the output device request more
or fewer frames, and blocking either callback until the other catches up can
cause an audio dropout. The boundary must therefore be asynchronous.

## Shared clock and shared identity

Neume accepts a shared clock only when input and output use the same exact
backend-qualified device identity and rate. The rule deliberately does not
infer synchronization from a display name, a rate, a common vendor, or two
devices connected to the same computer.

Some professional interfaces can synchronize through word clock or a digital
audio link while retaining different host identities. The current profile
model still treats them as independent because the host catalog does not prove
that external synchronization. Bounded adaptation remains safe in that case
and its measured correction should settle near zero.

## Bounded adaptation

For independent devices, the input callback writes complete interleaved frames
to a fixed ring. It drops a complete newest frame when no complete frame fits,
so channel phase cannot slip. The output callback observes queue fill and
changes the interpolation step by a bounded number of parts per million.

At nominal rates `r_in` and `r_out`, the source step begins at
`r_in / r_out`. A proportional controller adds a small correction based on the
difference between current and target fill. Positive correction consumes input
faster; negative correction consumes it more slowly. Clamping that correction
is important. Without a limit, a wiring or configuration error could become a
large and musically misleading pitch and duration change.

The bridge waits for its target prefill before emitting captured audio. If a
running source empties, the remaining output block is silent, an underrun is
counted, and the bridge returns to prefill. Overruns, underruns, current fill,
accepted frames, output frames, and correction are all observable.

## Which clock a recording uses

Physical mapping happens first. The input callback selects declared hardware
channels, applies polarity, and produces one logical frame. Shared-device
input enters the existing recorder ring. Independent-device input enters the
bridge, is rendered once per output callback, and only then enters the loop
recorder.

That ordering matters. A four-bar take must contain the number of frames the
output transport used for four bars, not whatever count a slightly fast input
oscillator happened to deliver. Mapping before adaptation preserves channel
meaning; recording after adaptation preserves musical duration.

## Drift and latency answer different questions

Drift measures accumulated rate difference over time. Callback jitter measures
variation in when blocks arrive. Device latency measures the backend's
timestamp distance from callback time to capture or playback. Round-trip
latency measures an actual signal leaving an output and returning through an
input. None is a substitute for another.

Neume keeps these observations separate:

- `ClockDriftSnapshot` compares cumulative input and output progress from a
  common observation epoch;
- `CallbackLatencySnapshot` reports actual block sizes, callback-period
  variation, backend timestamp latency when available, and a conservative
  one-way estimate;
- `AsyncBridgeSnapshot` reports queue health and active correction;
- `RoundTripCalibration` reports robust physical loopback trials only after a
  probe is detected.

This separation keeps diagnostics honest. A requested 256-frame buffer is an
intent. A 256-frame callback is an observation. Neither proves that converters,
driver safety buffers, and physical routing add no further delay.

## Reopen and reload boundaries

An exact audio reopen prepares a new stream pair and bridge before disturbing
the active pair. It pauses the old callbacks, stages the replacement ownership,
starts the replacement transaction, and restores the old recorder identity and
armed-track state if start fails. Successful reopen resets drift baselines,
bridge counters, callback telemetry, and any calibration tied to the old
physical path.

A full session reload does not change the immutable audio open plan. It may
replace named channel maps only when their logical input width remains the
same. A width change requires a runtime restart because recorder and bridge
storage were bounded for the original topology.
