# Keep spectra and ratio lattices distinct

Time budget: about fifteen minutes.

Begin with two ways of authoring frequency relationships.

A **partial spectrum** describes explicitly indexed components. A component
has a frequency relative to a reference and a linear amplitude relative to the
other components. For an ideal harmonic spectrum, partial `n` has frequency
ratio `n/1`. Real instruments need not be exact: the UNSW Music Acoustics
overview notes that many wind and bowed-string sounds are close to harmonic,
while plucked strings and percussion can exhibit significant inharmonicity.

A **prime lattice** describes intervals as integer exponents of named prime
generators. In the basis `(2,3,5,7)`, coordinate `[-2,0,1,0]` is

\\[
2^{-2} 3^0 5^1 7^0 = \frac{5}{4}.
\\]

That coordinate is an authored relationship. It does not assert that the
ratio was measured as the fifth partial of a recorded sound.

## Author exact ratios

```neume
{{#include ../../../../examples/book/spectral/inharmonic-breath.neu:spectral_ratios}}
```

Every value is a reduced positive rational carrier. A ratio is not a MIDI
note, pitch class, floating-point frequency, or assertion of octave
equivalence. The amplitude values use the same exact carrier, but their role
is explicit when they enter `partial`.

## Build one indexed spectrum

```neume
{{#include ../../../../examples/book/spectral/inharmonic-breath.neu:spectral_spectrum}}
```

The spectrum selects six inharmonic components between `1/1` and `7/4`. This
is not a melody. The partials are simultaneous members of one sound object.
Exact amplitude ratios make the upper components progressively quieter:

| Partial | Frequency ratio | Amplitude ratio |
|---:|---:|---:|
| 1 | 1/1 | 1/1 |
| 2 | 9/8 | 1/2 |
| 3 | 5/4 | 1/3 |
| 4 | 11/8 | 1/4 |
| 5 | 3/2 | 1/5 |
| 6 | 7/4 | 1/6 |

Amplitude here is a linear scalar, not decibels and not perceived loudness.
Phase and envelope are absent. The later renderer must decide how components
enter, leave, and pan.

## Notice what the lattice does not quotient

The lower-level Rust API can also realize a `LatticeSonority` such as

```text
1/1, 5/4, 3/2, 7/4, 2/1, 5/2
```

The values `2/1` and `5/2` remain above the first octave. The bare lattice does
not fold ratios into `[1,2)`, assume octave equivalence, or map to pitch
classes. Translating the lattice by coordinate `[0,1,0,0]` multiplies every
point by `3/1`; it does not silently divide results by powers of two.

If your musical practice needs octave reduction, register bounds, or a
different equivalence relation, that belongs in an explicit transform or
realization policy.

## Why keep partial index after projection?

`PartialSpectrum::ratio_sonority()` projects frequency components into a
canonical `RatioSonority`, but the spectrum remains available. The projection
sorts and deduplicates exact ratios; it cannot retain which measured peak was
called partial 7, nor its original amplitude, unless the source survives.

Coincident frequency ratios are therefore diagnosed when constructing a
spectral realization plan. Two indexed components that land on the same exact
frequency need an explicit merge policy: should amplitudes add, should phases
interfere, or should one component win? The package refuses to guess.

## Acoustics checkpoint

The harmonic series formula is simple:

\\[
f_n = n f_1.
\\]

Its interpretation is not. A harmonic component in the spectrum of a periodic
sound, a resonance of an instrument, and a note played by overblowing are
related concepts but not interchangeable names. The
[UNSW flute-acoustics explanation](https://www.phys.unsw.edu.au/jw/fluteacoustics.html)
is especially useful on this terminology.

The code's `SpectralPartial::harmonic` means only that the component frequency
is exactly `index/1` relative to the reference. It does not claim that a real
instrument produces that exact resonance or amplitude.

## Make one compositional decision

Compare the authored spectrum with a compressed lattice sonority. In the
study, the spectrum itself moves through several exact fields:

- wide spacing reads more like a single bright spectral object;
- compressed spacing exposes beating and chord-like interaction;
- the path between them is as important as either endpoint.

This is a compositional hypothesis to test by listening, not a theorem of the
ratio types.

[Next: shape the exact trajectory](./02-retuning-trajectory.md)
