# neume-dsp

`neume-dsp` provides Neume's built-in real-time audio effects, analysis
meters, and automation-ready effect chains.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate to process stereo audio inside Neume's live and offline
rendering paths.

## Highlights

- Parametric EQ, compressor, FDN reverb, delay, saturator, and limiter.
- Bit crushing, coarse pitch, formant filtering, and chain composition.
- LUFS, true-peak, spectrum, and waveform analysis.
- Parameter automation designed for real-time use.

## Use

Effects are normally declared in `.neu` or inserted through the live runtime:

```sh
cargo test -p neume-dsp
```

## Boundaries

This crate processes audio samples. MIDI event transformations live in
`neume-pattern-transform`, while plugin effects are hosted by `neume-rt`.

## Documentation

See the [DSP effect reference](../../book/src/reference/dsp-effects.md) and
[Write an effect chain](../../book/src/how-to/write-effect-chain.md).
