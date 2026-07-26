# Compose a spectral process with exact ratios

In this tutorial you will compose a thirty-two-second sound object that begins
as a harmonic spectrum, bends into an inharmonic field, compresses into a
seven-limit ratio lattice, opens again, and returns. The exact version renders
to stereo WAV. A second target produces a fixed-note Standard MIDI File and
retains the signed tuning error for every approximated entity.

This is not an overtone scale. Six partial-like entities enter close enough to
fuse, remain present through a continuous transformation, and leave in a slow
breath. Their ratios shape a changing timbre and harmony together.

You will use four existing abstractions:

- `PartialSpectrum`, which retains partial index, exact frequency ratio, and
  exact linear amplitude ratio;
- `LatticeSonority`, which retains authored prime-exponent coordinates;
- `RetuningTrajectory`, which keeps entity identity stable across exact
  time-stamped sonorities;
- `SpectralRealizationPlan`, whose finite candidates are selected by target
  capabilities before a materializer emits events and controls.

## What “spectral” means here

The word covers several histories and techniques. This tutorial is informed by
French spectral composition, especially its concern with the internal
structure of sound and gradual processes, but it does not claim to reproduce
the practice of Gérard Grisey, Tristan Murail, or any school.

Grisey wrote that spectral music was not merely a question of tone color; he
located its origin in time and in transitions between sounds. His short primary
essay,
[“Did You Say Spectral?”](https://doi.org/10.1080/07494460000640311),
is the central aesthetic source for this tutorial. IRCAM's detailed
[analysis of *Prologue*](https://ressources.ircam.fr/en/analysis/analyse-de-i-prologue-i-%281976%29-de-gerard-grisey)
shows a concrete harmonic-to-inharmonic-to-noise process and stresses that the
source spectrum supplies more than a reservoir of pitches.

Our study borrows only the broad compositional lesson: make a sound model and
its transformation unfold in time. Its ratios, durations, and form are newly
authored for the tutorial.

## Exact ratios are not synonymous with spectralism

An exact ratio lattice belongs to just-intonation mathematics whether or not a
composer uses it spectrally. Conversely, spectral composers may use measured
frequencies, tempered approximations, instrumental multiphonics, noise,
inharmonic spectra, or computer synthesis without organizing everything as a
prime lattice.

Neume places spectra and lattices in one package because both can project to
exact positive frequency-ratio sonorities and share a realization boundary.
It keeps them as distinct source types so that convenience does not become a
historical claim.

## What you will build

Follow the chapters in order:

1. [Keep spectra and ratio lattices distinct](./01-spectrum-and-lattice.md)
2. [Shape a process as an exact trajectory](./02-retuning-trajectory.md)
3. [Select a target by capability](./03-target-realization.md)
4. [Render and hear the complete study](./04-render-and-listen.md)

All displayed Rust is included from
`crates/neume-book-tests/tests/spectral_tutorial.rs`. Compile the example
before starting:

```text
cargo test -p neume-book-tests --test spectral_tutorial --no-run
```

The final test performs exact candidate selection and materialization, renders
the WAV sample by sample, writes the MIDI approximation, and checks both files.

## Research and listening trail

The tutorial draws on these primary or institutional sources:

- Gérard Grisey,
  [“Did You Say Spectral?”](https://doi.org/10.1080/07494460000640311),
  *Contemporary Music Review* 19/3 (2000), 1-3;
- Tristan Murail,
  [“The Revolution of Complex Sounds”](https://doi.org/10.1080/07494460500154780),
  *Contemporary Music Review* 24/2-3 (2005), 121-135;
- IRCAM,
  [analysis of Grisey's *Prologue*](https://ressources.ircam.fr/en/analysis/analyse-de-i-prologue-i-%281976%29-de-gerard-grisey),
  including its discussion of selected partials, approximation, neumes, and
  large-scale transformation;
- the University of New South Wales Music Acoustics group,
  [“What is a Sound Spectrum?”](https://www.phys.unsw.edu.au/jw/sound.spectrum.html)
  and
  [“How harmonic are harmonics?”](https://www.phys.unsw.edu.au/jw/harmonics.html),
  for careful physical terminology and real-instrument qualifications;
- William Sethares,
  [“Local Consonance and the Relationship Between Timbre and Scale”](https://minds.wisconsin.edu/handle/1793/9496),
  *Journal of the Acoustical Society of America* 94/3 (1993), 1218-1228,
  for one explicit computational account of relationships between spectra and
  tuning.

Sethares's model is not implemented by `neume-spectral`, and this tutorial
does not label its predictions culturally universal. It is included because
it makes a technically precise, testable connection between spectral makeup
and tuning rather than treating “consonance” as an unexplained adjective.

## Model limits

The package and tutorial do not model phase, bandwidth, noise, room acoustics,
auditory streaming, masking, loudness perception, instrumental technique, or
the analysis of recorded sound. Exact rational endpoints do not prove
perceptual consonance. The renderer uses sine components and a declared
log-frequency interpolation; it is one target adapter, not an acoustic
instrument simulation.
