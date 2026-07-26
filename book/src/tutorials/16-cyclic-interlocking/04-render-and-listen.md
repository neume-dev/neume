# Render with metallic paired synthesis

Time budget: about thirty minutes.

The final function realizes the plan once, derives an explicitly paired target,
and writes both audio and MIDI.

```rust,ignore
{{#include ../../../../crates/neume-book-tests/tests/cyclic_interlocking_tutorial.rs:bronze_render}}
```

The full renderer behind this function uses `DefaultSynth`, Neume's built-in
multitimbral instrument. It configures:

| Target layer | Channels | Built-in preset |
|---|---:|---|
| polos pair | 0-1 | `fm_bell` |
| sangsih pair | 2-3 | `glass_bell` |
| cycle boundary | 4 | `fm_bell_chain` |
| midpoint boundary | 5 | `bell` |
| slower core | 6 | `evolving_bell` |

These metallic and resonant patches make attack sharing, decay, and density
audible. They are electronic synthesizer presets, not samples or physical
models of Balinese instruments.

## Make paired tuning explicit

Every sounding channel uses Neume's representative seven-degree `pelog`
`TuningTable`. The interlocking roles are doubled:

- lower partner reference: 436.5 Hz;
- upper partner reference: 443.5 Hz.

The seven-hertz difference at reference key 69 creates audible beating when
partners sound together.

This simple method scales the frequency difference with register. Vitale
describes modern kebyar paired differences of roughly six to ten cycles per
second across a broad range, which requires register-dependent tuning and
stretched octaves. The tutorial does **not** implement that specialist tuning
practice. It documents the mismatch instead of calling two detuned presets an
authentic ombak model.

The built-in `pelog` table is likewise representative. Individual gamelan
tunings vary and instruments belong to a tuned set. A reusable registry table
cannot stand in for an ensemble.

## Run all executable checks

```text
cargo test -p neume-book-tests --test cyclic_interlocking_tutorial -- --nocapture
```

The test:

1. validates cycle, grouping, point, and source extent;
2. closes and folds the twelve-cycle hierarchy;
3. proves phase coverage and complementarity at both densities;
4. realizes all roles through one capability-checked candidate;
5. checks assignments, correspondence, and package event counts;
6. creates paired role voices and the slower core;
7. renders the built-in synth block by block;
8. writes and reopens a stereo 48 kHz floating-point WAV;
9. writes a Standard MIDI File and checks both artifacts are substantial.

To retain them:

```text
cargo test -p neume-book-tests --test cyclic_interlocking_tutorial write_cyclic_interlocking_study_artifacts -- --ignored --nocapture
```

Play or import:

```text
target/book/bronze-flower.wav
target/book/bronze-flower.mid
```

The WAV is canonical for this listening study because it retains the built-in
pelog tables, paired tuning, patches, effects, and decays. The MIDI file
contains the multichannel note schedule but no tuning messages or preset
bank. A DAW playing it in ordinary 12-EDO will not reproduce the WAV.

## Listen through the thirty-second form

### 0 to 7.5 seconds: emergence

Eight interlocking attacks occupy each cycle instead of sixteen. Listen for
the 2.5-second return of the low boundary and the halfway marker. The slower
four-tone core should remain distinguishable from the fast metallic layer.

### 7.5 to 22.5 seconds: full flower

All sixteen phase positions sound. Polos and sangsih remain individually
disjoint, but their paired target voices make each owned attack shimmer.
Listen for the combined contour rising into the second half of the cycle and
turning back before the next anchor.

### 22.5 to 30 seconds: release

Density returns to one half without changing BPM or cycle length. This is a
real thinning of attacks, not a half-time relabeling. The boundary and core
continue to orient the remaining space.

### 30 to 34 seconds: resonance

No new structural events occur. Four target seconds let the built-in bell
patches and reverb decay. The tail is audio-target behavior, not an extra
cycle in the hierarchy.

## Compare with accountable listening

Now listen to:

- Wayne Vitale's technical distinctions while following his notated examples;
- restored performances in the
  [Bali 1928 archive](https://bali1928.net/recordings/);
- contrasting ensemble contexts on
  [Smithsonian Folkways](https://folkways.si.edu/bali-court-music-and-banjar-music/world/music/album/smithsonian).

Ask how real performances exceed the model:

- Are complementary subsets simple alternation or grouped figures?
- Where do the fast parts converge with a slower melody?
- How precisely are sounds damped?
- Which instruments lead, cue, or punctuate?
- How do dynamics and tempo change?
- How does paired tuning behave across register?
- What social or performance context gives the music meaning?

Those questions should generate new package abstractions and provenance, not
encourage post-hoc authenticity labels.

## Continue at the right layer

Try one focused extension:

- alter the cycle contour without changing phase ownership;
- author a more complex collision-free role partition;
- add a nested ensemble operation and a target mapping for its leaf roles;
- replace the representative tuning with measured frequencies from a source
  you are licensed and competent to model;
- type the structural-to-paired orchestration correspondence;
- add damping as a target technique rather than truncating arbitrary events;
- write a capacity-failure test for a smaller backend.

The central habit is to keep cycle, hierarchy, density, role ownership,
punctuation, realization, orchestration, tuning, and synthesis separate enough
that each claim can be inspected.

## Verification boundary

The tests prove software structure and valid artifacts. They do not prove
idiomatic kotekan, correct pelog, correct ombak, playable technique, repertoire
membership, or cultural authority.

[Previous: split and realize roles](./03-roles-and-realization.md) ·
[Tutorial overview](./index.md)
