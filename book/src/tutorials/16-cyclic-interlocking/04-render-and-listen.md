# Render the cycle flower

Time budget: about thirty minutes.

The composer-facing source realizes the complete package plan once and assigns
the retained event result to a voice.

```neume
{{#include ../../../../examples/book/cyclic-interlocking/cycle-flower.neu:cyclic_realization}}
```

Play it from the workspace root:

```text
cargo run --release -p neume-cli -- play examples/book/cyclic-interlocking/cycle-flower.neu --audio-profile /path/to/studio.toml
```

The language example uses the built-in `fm_bell` synth so that the density arc
and boundary attacks remain clear. To save its audio:

```text
cargo run --release -p neume-cli -- play \
  examples/book/cyclic-interlocking/cycle-flower.neu \
  --output /tmp/cycle-flower.wav
```

## Inspect the retained structure

Run the executable language contract:

```text
cargo test -p neume-book-tests --test cyclic_interlocking_dsl_tutorial
```

It checks parse, elaboration, denotation, canonical unparse and reparse,
global realization, scheduling, phase coverage, and provenance inspection.
The retained result exposes:

- the `bronze-flower-source` identity;
- `polos` and `sangsih` with their owned phases;
- the half, full, half density arc;
- the pointed cycle anchor;
- cycle and midpoint boundary roles with phase and level;
- the four-part ensemble capacity;
- realization trace and correspondence identity.

To write a Standard MIDI File:

```text
cargo test -p neume-book-tests --test cyclic_interlocking_dsl_tutorial \
  write_cycle_flower_midi -- --ignored --nocapture
```

Play or import:

```text
target/book/cycle-flower.mid
```

## Listen through the thirty-second form

### 0 to 7.5 seconds: emergence

Eight interlocking attacks occupy each cycle instead of sixteen. Listen for
the 2.5-second return of the low boundary and the halfway marker.

### 7.5 to 22.5 seconds: full flower

All sixteen phase positions sound. Polos and sangsih remain individually
disjoint. Listen for the combined contour rising into the second half of the
cycle and turning back before the next anchor.

### 22.5 to 30 seconds: release

Density returns to one half without changing BPM or cycle length. This is a
real thinning of attacks, not a half-time relabeling. Boundary punctuation
continues to orient the remaining space.

## Study the advanced paired target

The lower-level Rust renderer derives an explicitly paired target and writes
audio and MIDI:

```rust,ignore
{{#include ../../../../crates/neume-book-tests/tests/cyclic_interlocking_tutorial.rs:bronze_render}}
```

It configures several built-in metallic presets, a representative `pelog`
tuning table, lower and upper copies of the interlocking roles, a slower core,
and an audio tail. These are explicit target-design choices, not universal
cyclic structure.

Run it:

```text
cargo test -p neume-book-tests --test cyclic_interlocking_tutorial
```

To retain its artifacts:

```text
cargo test -p neume-book-tests --test cyclic_interlocking_tutorial \
  write_cyclic_interlocking_study_artifacts -- --ignored --nocapture
```

The advanced WAV retains built-in tuning tables, paired tuning, patches,
effects, and decays. Its MIDI file contains the multichannel note schedule but
no tuning messages or preset bank.

This simple paired target does not implement specialist Balinese instrument
tuning. Vitale describes beating relationships that require
register-dependent tuning and stretched octaves. Individual gamelan tunings
also vary and instruments belong to a tuned set.

## Compare with accountable listening

Listen to:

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
encourage authenticity labels after the fact.

## Verification boundary

The tests prove finite cycle structure, exact density ratios, complete phase
ownership, boundary placement, explicit target capacity, global realization,
retained provenance, and valid artifacts.

They do not prove idiomatic kotekan, correct pelog, correct ombak, playable
technique, repertoire membership, or cultural authority.

[Previous: split and realize roles](./03-roles-and-realization.md) ·
[Tutorial overview](./index.md)
