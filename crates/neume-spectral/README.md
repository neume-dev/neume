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

The spectral tutorial exercises the complete package through concise Neume
source:

```sh
cargo test -p neume-book-tests --test spectral_dsl_tutorial
```

An exact spectrum remains structural until a target is requested:

```neume
use org.neume.ratio_spectral exposing [ratio, partial, partial_spectrum, retuning_point, retuning_trajectory, realization_plan, with_retuning, midi_approximation]
one = ratio(1, over=1)
third = ratio(5, over=4)
spectrum = partial_spectrum([
  partial(one, index=1, amplitude=one),
  partial(third, index=3, amplitude=ratio(1, over=2))
])
origin = retuning_point([one, third], tick=0)
arrival = retuning_point([one, ratio(6, over=5)], tick=1920)
path = retuning_trajectory([origin, arrival])
plan = realization_plan(spectrum, reference_midi=57) |> with_retuning(trajectory=path)
events = realize(plan, with=midi_approximation(), seed=57)
```

## Boundaries

Equal-tempered MIDI is an explicitly lossy output option, not the package's
structural pitch model. The approximation retains every exact source ratio,
criterion, and signed error. Continuous exact realization remains a distinct
capability target.

## Documentation

See the [spectral tutorial](../../book/src/tutorials/14-spectral/index.md) and
[Verification limits](../../book/src/explanation/verification-limits.md).
