# DSP effects

`crates/neume-dsp/` ships six stereo audio effects. Every effect
holds a `*Params` parameter struct (serialisable; used by
`neume_live::EffectChain` to persist sessions) and exposes
`new(sample_rate)`, `set_params(...)`, `process_frame(&mut l, &mut
r)`, and `process_buffer(&mut [f32])` where the buffer is
interleaved stereo.

## `EqEight`

`crates/neume-dsp/src/eq.rs`. Eight-band parametric EQ over
topology-preserving state-variable filters (Andrew Simper /
Cytomic).

Band modes (`BandMode`):

```text
LowCut12   LowCut48
LowShelf
Bell
Notch
HighShelf
HighCut12  HighCut48
```

`EqEightParams` has eight `Band { mode, frequency_hz, gain_db, q,
enabled }` entries plus `enabled` (global). `from_params` rebuilds
the SVF coefficients for every band.

## `Compressor`

`crates/neume-dsp/src/compressor.rs`. Feedforward compressor with
soft knee (Giannoulis / Massberg / Reiss, JAES 2012).

`CompressorParams`:

```text
threshold_db     // typical -24 .. -6
ratio            // 1.0 (no compression) .. 20.0 (limiting)
knee_db          // 0.0 (hard) .. 12.0 (broad soft knee)
attack_ms
release_ms
makeup_db
detector: Peak | Rms
sidechain: bool  // when true, an external feed drives the detector
```

The detector lives in the dB domain so attack / release are
absolute and ratio-independent. RMS detector window is fixed at
`16 ms` worth of samples.

## `Reverb`

`crates/neume-dsp/src/reverb.rs`. Eight-tap feedback delay
network (Jot 1992) with a Hadamard mixing matrix and one-pole
damping in the feedback path. Delay lengths are mutually prime:
`821, 991, 1163, 1289, 1483, 1801, 2027, 2333` samples.

`ReverbParams`:

```text
predelay_ms      // 0 .. 100
size             // 0 .. 1, scales the delay lengths
decay_s          // RT60 estimate
damping          // 0 .. 1, HF roll-off in the feedback path
width            // 0 .. 1, stereo spread
mix              // 0 (dry) .. 1 (wet)
```

A Schroeder-style 4-stage diffusion front-end smooths the early
reflections before the FDN.

## `Delay`

`crates/neume-dsp/src/delay.rs`. Stereo delay with cross-feed and
filtered feedback.

`DelayParams`:

```text
time_l_ms
time_r_ms
feedback         // 0 .. 0.98
cross_feed       // 0 .. 1, L -> R / R -> L proportion of feedback
lp_hz            // low-pass in the feedback loop
hp_hz            // high-pass in the feedback loop
mix              // 0 .. 1
```

Read taps use 4-point Hermite interpolation, so time changes do
not zipper. Maximum delay length is `MAX_DELAY_SECONDS = 4.0` per
channel.

## `Saturator`

`crates/neume-dsp/src/saturator.rs`. Soft / hard / analog wave
shaping with optional 2x oversampling through a 31-tap Kaiser FIR.

`SaturatorParams`:

```text
curve: Soft | Hard | Analog
drive_db
output_db
oversample: bool
mix
```

`Analog` is a class-A polynomial that softens the upper rail more
than the lower rail.

## `Limiter`

`crates/neume-dsp/src/limiter.rs`. Lookahead peak limiter
(Geraint Luff's blog post, "Lookahead limiter design"). Moving-max
over the lookahead window plus a forwards smoothing pass yields a
release curve that does not pump.

`LimiterParams`:

```text
ceiling_db       // -inf .. 0
release_ms
lookahead_ms     // typical 1 .. 5
```

`Limiter::latency_samples()` returns the lookahead in samples so
downstream code can align it.

## `EffectChain`

`crates/neume-live/src/effect.rs`.

`EffectChain::from_slots(sample_rate, &slots)` instantiates a
sequence of effects from serialised `EffectSlot` records:

```rust
pub struct EffectSlot {
    pub name: String,
    pub enabled: bool,
    pub kind: EffectKind,                  // Eq, Compressor, Reverb, Delay, Saturator, Limiter
}
```

`process_frame(&mut l, &mut r)` walks the chain in slot order,
skipping any slot whose `enabled` is false. The slot is what gets
persisted in a `Track`; the chain is the audio-thread runtime
instance.

`Track::effects` is the per-track FX chain. The chain is
constructed inside the audio thread when the engine adopts a
session; the audio path is real-time-safe (no allocations per
sample).
