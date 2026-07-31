# Render and hear the complete study

Time budget: about twenty minutes.

The final source attaches the exact trajectory to its plan, selects the named
fixed-MIDI bridge, and places the materialized result on a sustained additive
synth bus:

```neume
{{#include ../../../../examples/book/spectral/inharmonic-breath.neu:spectral_realization}}
```

These three lines cross three distinct abstractions:

1. `with_retuning` is a pure structural transform. Exact source ratios,
   amplitudes, control-point ticks, and endpoint ratios remain in the plan.
2. `midi_approximation()` is a target declaration. It does not mutate the
   source or pretend to provide continuous tuning.
3. `voice` consumes the retained `MaterializationPlan<MidiEvent>` through the
   generic scheduler.

The `fm_organ` preset uses an additive six-carrier topology. Its sustained
envelope and parallel carriers suit a fused spectral object better than a
short percussive patch. The preset is still only the listening target. It is
not part of the exact spectral carrier.

## Run every public surface

```text
cargo test -p neume-book-tests --test spectral_dsl_tutorial -- --nocapture
```

The test:

1. parses and elaborates the complete `.neu` source;
2. verifies the registered retuning transform and explicit realizer;
3. denotes, unparses, reparses, and schedules the study;
4. checks all six exact ratio records beside the MIDI approximation;
5. checks target, criterion, signed-error, trace, and correspondence evidence;
6. writes and validates a temporary Standard MIDI File.

This is also the executable contract behind the spectral row of the
cross-theory acceptance matrix.

## Play it

```text
cargo run -p neume-cli -- play examples/book/spectral/inharmonic-breath.neu --audio-profile /path/to/studio.toml
```

To keep a MIDI artifact, run:

```text
cargo test -p neume-book-tests --test spectral_dsl_tutorial write_spectral_tutorial_midi -- --ignored --nocapture
```

The file is written to:

```text
target/book/inharmonic-breath.mid
```

Import it into a DAW and choose a sustained, spectrally simple patch if you
want to compare the fixed notes with a later exact-ratio rendering.

## Listen critically

The fixed-MIDI target emits the approximated opening sonority as six
simultaneous notes. It cannot render the authored continuous trajectory. This
is an important negative result, not a missing silent fallback.

Listen for:

- whether the six notes fuse into one object or separate into a chord;
- how the `11/8` and `7/4` approximations affect beating;
- whether the additive preset clarifies or masks the inharmonic relationships;
- how register and playback level alter the perceived balance.

The exact source trajectory describes a conceptual four-stage process:

| Region | Exact structural role |
|---|---|
| 0 to 4 seconds | inharmonic source object |
| 4 to 8 seconds | compressed rational field |
| 8 to 12 seconds | brightened inharmonic field |
| 12 seconds onward | exact source return |

You will not hear those continuous transitions from this fixed-note MIDI
target. To render them lawfully, use `RatioMaterializer` with an instrument
profile that declares `PerEntityContinuous` tuning and continuous signal
output. The lower-level `spectral_tutorial` Rust test exercises exactly that
path and writes a transparent additive WAV.

## Inspect the approximation

The selected concrete entities retain:

- exact frequency numerator and denominator;
- exact amplitude numerator and denominator;
- approximated MIDI note;
- `nearest_twelve_edo_semitone` criterion;
- signed error in thousandths of a cent;
- one correspondence branch from the authored plan;
- one concrete trace through realization and materialization.

This evidence distinguishes two claims. The source asks for a continuous exact
trajectory. The selected target provides fixed discrete MIDI. A user can see
both without treating the approximation as the new source.

## Develop the piece without making it a scale

Try one change at a time:

- choose a different sparse set of partial ratios and rebalance amplitudes;
- lengthen one process region instead of adding more pitches;
- add an exact trajectory point while retaining six entity positions;
- change the sustained synth target without changing the structural plan;
- add a tuning-capable materializer instead of weakening the exact carrier;
- compare logarithmic, stepped, and performer-controlled interpolation in
  separate target adapters.

Avoid demonstrating ratios as an ascending sequence of equal notes. That
reveals numerical order but destroys the main compositional idea: a spectrum
is one sound object, and its internal transformation is the form.

## Verification boundary

The tests prove exact endpoint arithmetic, cardinality and time invariants,
capability-sensitive candidate selection, approximation evidence,
materialization provenance, and valid MIDI output.

They do not prove perceptual fusion, aesthetic success, or membership in one
historical school. The listening instructions are hypotheses for critical
audition.

[Previous: target realization](./03-target-realization.md)

[Tutorial overview](./index.md)
