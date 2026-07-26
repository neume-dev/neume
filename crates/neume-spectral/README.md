# neume-spectral

`neume-spectral` is Neume's opt-in package for exact-ratio lattices and
spectral structures.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate to model partial spectra, exact frequency ratios, prime-exponent
lattices, retuning trajectories, and target-aware realization.

## Highlights

- Exact positive-ratio and prime-basis carriers.
- Ratio and lattice sonorities without modulo-12 assumptions.
- Partial-spectrum analysis and structural trajectories.
- Explicit realization criteria for bend-capable and fixed-MIDI targets.

## Use

The spectral tutorial exercises the complete package:

```sh
cargo test -p neume-spectral
```

## Boundaries

Equal-tempered MIDI is an explicitly lossy output option, not the package's
structural pitch model.

## Documentation

See the [spectral tutorial](../../book/src/tutorials/14-spectral/index.md) and
[Verification limits](../../book/src/explanation/verification-limits.md).
