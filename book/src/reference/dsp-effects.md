# DSP effects

The neume-dsp crate ships real-time-safe stereo effects. Each effect has a `Params` struct with keyword arguments matching the field names; the `send NAME : EFFECT KW=V ...` declaration form constructs the params from the kwargs.

Sources live under [`crates/neume-dsp/src/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-dsp).

## Effect surface

| Effect | DSL keyword | Params struct | Source |
| --- | --- | --- | --- |
| Reverb (FDN) | `reverb` | `ReverbParams` | [`reverb.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsp/src/reverb.rs) |
| Delay | `delay` | `DelayParams` | [`delay.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsp/src/delay.rs) |
| Compressor | `compressor` | `CompressorParams` | [`compressor.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsp/src/compressor.rs) |
| EQ (8-band) | `eq` | `EqEightParams` / `BandParams` | [`eq.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsp/src/eq.rs) |
| Saturator | `saturator` | `SaturatorParams` | [`saturator.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsp/src/saturator.rs) |
| Limiter | `limiter` | `LimiterParams` | [`limiter.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsp/src/limiter.rs) |
| Bit crusher | `bit_crush` | `BitCrushParams` | [`bit_crush.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsp/src/bit_crush.rs) |
| Coarse pitch | `coarse_pitch` | `CoarsePitchParams` | [`coarse_pitch.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsp/src/coarse_pitch.rs) |
| Formant | `formant` | `FormantParams` | [`formant.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsp/src/formant.rs) |
| LUFS meter | (read-only) | `LoudnessMeter` | [`lufs.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsp/src/lufs.rs) |
| Spectrum | (read-only) | `SpectrumParams` | [`spectrum.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsp/src/spectrum.rs) |

## Per-effect parameters

### Reverb (FDN)

```neume
send room : reverb decay=2.2 damping=0.50 width=0.95 predelay_ms=30 mix=1.0
```

| Param | Range | What it controls |
| --- | --- | --- |
| `decay` | 0.1..30.0 seconds | Reverberation time. |
| `damping` | 0.0..1.0 | High-frequency damping (0 = bright, 1 = dark). |
| `width` | 0.0..1.0 | Stereo width of the reverb tail. |
| `predelay_ms` | 0..200 ms | Pre-delay before the wet signal starts. |
| `mix` | 0.0..1.0 | Dry / wet ratio. |
| `size` | 0.0..1.0 | Room size (network density). |

Feedback Delay Network reverb with eight delay lines, randomised pre-delays, low-pass damping in the feedback path.

### Delay

```neume
send slap : delay time=0.369 feedback=0.40 cross_feed=0.30 lp_hz=5000 hp_hz=200 mix=1.0
```

| Param | Range | What it controls |
| --- | --- | --- |
| `time` | 0.0..4.0 seconds | Delay time. |
| `feedback` | 0.0..0.99 | Feedback amount. |
| `cross_feed` | 0.0..1.0 | Ping-pong cross-feedback. |
| `lp_hz` | 200..20000 | Low-pass cutoff in the feedback loop. |
| `hp_hz` | 20..2000 | High-pass cutoff in the feedback loop. |
| `mix` | 0.0..1.0 | Dry / wet ratio. |

### Compressor

```neume
send bus_comp : compressor threshold=-14 ratio=2.0 knee=10 attack=20 release=100
```

| Param | Range | What it controls |
| --- | --- | --- |
| `threshold` | -60..0 dB | Compression threshold. |
| `ratio` | 1.0..20.0 | Compression ratio (`Inf` for limiting). |
| `knee` | 0..20 dB | Soft-knee width. |
| `attack` | 0.1..200 ms | Attack time. |
| `release` | 1..2000 ms | Release time. |
| `makeup_db` | -20..20 dB | Make-up gain. |
| `detector` | `:peak` or `:rms` | Detector type. |

### EQ (8-band)

```neume
send pre_eq : eq bands=[
  { freq=60, q=0.7, gain=2.5, mode=:low_shelf },
  { freq=200, q=1.0, gain=-1.5, mode=:bell },
  ...
]
```

Eight bands of biquad filter. Each band has `freq`, `q`, `gain` (dB), `mode` (`:low_shelf`, `:bell`, `:notch`, `:high_shelf`, `:low_pass`, `:high_pass`, `:band_pass`, `:all_pass`).

### Saturator

```neume
send drive : saturator curve=:tanh drive=2.0 mix=0.8
```

| Param | Range | What it controls |
| --- | --- | --- |
| `curve` | `:tanh`, `:sin`, `:tape`, `:tube`, `:soft_clip`, `:hard_clip` | Nonlinearity shape. |
| `drive` | 0.0..10.0 | Input gain into the nonlinearity. |
| `mix` | 0.0..1.0 | Dry / wet ratio. |
| `oversample` | 1, 2, 4 | Oversampling factor. |

### Limiter

```neume
send master_limit : limiter ceiling=-0.3 lookahead_ms=2 release=50
```

| Param | Range | What it controls |
| --- | --- | --- |
| `ceiling` | -20..0 dB | Peak ceiling. |
| `lookahead_ms` | 0..10 ms | Lookahead time. |
| `release` | 1..2000 ms | Release time. |

### Bit crusher

```neume
send crush : bit_crush bits=8 sample_rate_hz=22050 mix=0.5
```

| Param | Range | What it controls |
| --- | --- | --- |
| `bits` | 1..16 | Bit depth reduction. |
| `sample_rate_hz` | 1000..48000 | Sample-rate reduction. |
| `mix` | 0.0..1.0 | Dry / wet ratio. |

### Coarse pitch

Integer-semitone pitch shift via FFT phase vocoder. Parameters: `semitones` (-24..24), `mix`.

### Formant

Vowel-formant filter (the cylindrical-tube model). Parameters: `vowel` (`:a`, `:e`, `:i`, `:o`, `:u`), `morph` (0..1 between adjacent vowels), `q`.

### LUFS meter

Read-only EBU R128 momentary / short-term / integrated LUFS plus true-peak. Used by the TUI's F11 overlay and by `neume meter`. Constants (`BLOCK_MOMENTARY_S`, `BLOCK_SHORT_TERM_S`, etc.) match the R128 specification.

### Spectrum

Read-only FFT analyser. Parameters: `fft_size` (default 2048), `hop` (default 1024), `weighting` (`:linear`, `:a`, `:k`). Used by the TUI's F10 overlay.

## Effect chain

The DSL's projection bus form lets you chain effects:

```neume
bus master = drums |> eq8 |> saturator |> limiter
```

Each step is an effect or a transform. Effects-on-a-bus go through the `EffectChain` struct (see [`chain.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsp/src/chain.rs)); under the hood every effect implements an `Automatable` trait so chain elements can be re-parametrised at runtime.

## See also

- [Reference: bus targets](./bus-targets.md) for the `send` declaration form.
- [Reference: declarations](./declarations.md) for the `send -> SEND amount=DB` route form.
- [How-to: write an effect chain](../how-to/write-effect-chain.md).
