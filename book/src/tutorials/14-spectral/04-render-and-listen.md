# Render and hear the complete study

Time budget: about twenty minutes.

The final function realizes the same structural plan twice.

- The exact target materializes six `RatioEvent` values, six continuous
  retuning controls, and twelve provenance records. A small additive renderer
  consumes that immutable plan and writes stereo WAV.
- The fixed-MIDI target materializes six simultaneous `MidiEvent` values,
  no continuous controls, and six provenance records. The ordinary MIDI writer
  exports the approximated opening sonority.

```rust,ignore
{{#include ../../../../crates/neume-book-tests/tests/spectral_tutorial.rs:spectral_render}}
```

The full renderer behind this function is also compiled by
`neume-book-tests`. It deliberately uses transparent synthesis:

- one sine oscillator per ratio entity;
- 55 Hz as the reference frequency;
- exact source amplitude ratios;
- log-frequency interpolation between exact control points;
- staggered 1.8-second component attacks;
- a three-second global entrance and four-second release;
- fixed equal-power stereo positions;
- gentle, asynchronous amplitude breathing;
- final peak normalization to 0.70.

Those are target and arrangement decisions, not fields smuggled into the
spectral model.

## Run the complete executable test

```text
cargo test -p neume-book-tests --test spectral_tutorial -- --nocapture
```

The test:

1. constructs and validates the spectrum and lattice;
2. constructs the five-point exact trajectory;
3. proves exact and fixed-MIDI contexts select different candidates;
4. checks retained ratio and approximation evidence;
5. materializes events, controls, and provenance;
6. renders a temporary 48 kHz stereo floating-point WAV;
7. writes a temporary Standard MIDI File;
8. reopens the WAV and checks its format.

To keep listening artifacts, run:

```text
cargo test -p neume-book-tests --test spectral_tutorial write_spectral_study_artifacts -- --ignored --nocapture
```

This writes:

```text
target/book/spectral-study.wav
target/book/spectral-12edo-approximation.mid
```

Play the WAV in any audio player. Import the MIDI file into a DAW and assign a
plain sine or organ-like patch; a harmonically dense preset can obscure the
tuning comparison by adding its own upper partials.

## Listen in four regions

### 0 to 8 seconds: emergence and perturbation

The six components enter 420 milliseconds apart, quickly enough to fuse into a
single evolving object rather than a scalar line. The initially harmonic
frequencies drift toward nearby rational perturbations. Listen for beating
appearing inside the sound.

### 8 to 16 seconds: compression

The wide spectrum contracts into the seven-limit lattice
`1/1, 5/4, 3/2, 7/4, 2/1, 5/2`. Register and timbre change together. Depending
on playback level and speakers, the result may become more chord-like or more
rough. That perceptual outcome is not encoded in the type.

### 16 to 24 seconds: reopening

The six entities spread toward
`1/1, 2/1, 13/4, 21/4, 29/4, 37/4`. The target interpolates continuously in
log-frequency space, so the middle voices do not jump between note names.

### 24 to 32 seconds: return and release

The harmonic spectrum returns while the global envelope falls away. Because
the opening amplitudes and entity identities persisted, the return is exact at
the final control point even though the intervening audio calculation used
floating-point oscillators.

## Compare the approximation honestly

The MIDI file contains only the opening sonority. That is not an arbitrary
omission: the selected fixed-note target has no declared continuous tuning
control. Its materializer refuses to pretend the exact trajectory survived.

Compare the fixed chord with the first seconds of the WAV. Differences are
easiest to hear on sustained, spectrally simple patches. Then inspect the
approximation reports in the test by temporarily printing:

```rust,ignore
for report in spectral_candidate_approximations(midi_candidate)? {
    println!("{}/{} -> MIDI {} ({:+} millicents)",
        report.source.numerator(),
        report.source.denominator(),
        report.midi_note,
        report.signed_error_millicents);
}
```

This diagnostic fragment is illustrative; the canonical executable assertions
remain in the included source.

## Develop the piece without making it a scale

Try one change at a time:

- choose a different sparse set of partial indices and re-balance their exact
  amplitudes;
- translate the lattice through its free-abelian group action;
- add another exact trajectory point while retaining six entities;
- lengthen the compressed region instead of adding more pitches;
- alter entry envelopes or stereo placement in the renderer without touching
  ratios;
- add a new target profile and materializer rather than weakening the exact
  plan.

Avoid demonstrating the ratios by playing them one after another at equal
durations. That reveals frequency order but destroys the central compositional
idea: a spectrum is a sound object, and the trajectory is a temporal process.

## Verification boundary

The tests prove exact endpoint arithmetic, cardinality and time invariants,
capability-sensitive candidate selection, approximation evidence,
materialization provenance, and valid output files.

They do not prove that the components perceptually fuse, that the process is
heard as harmonic-to-inharmonic, or that the result belongs to a particular
spectral tradition. The listening instructions are hypotheses for critical
audition, not acceptance criteria disguised as aesthetics.

[Previous: target realization](./03-target-realization.md) ·
[Tutorial overview](./index.md)
