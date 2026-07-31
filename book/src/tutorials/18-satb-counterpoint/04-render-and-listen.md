# Shape the listening target and render it

Time budget: about twenty minutes.

The selected structure currently contains equal durations and velocities.
Give it a phrase-shaped target:

```rust,ignore
{{#include ../../../../crates/neume-book-tests/tests/satb_counterpoint_tutorial.rs:canticle_target}}
```

Velocities rise through each phrase and relax at cadences. Ordinary half-note
frames last 920 of 960 ticks, leaving a small articulation. Position 7 lasts
840 ticks to create a phrase breath. The final tonic lasts 1,920 ticks.

These are target decisions, not counterpoint rules. A future notation or live
vocal target could retain the selected voices and map articulation differently.

## Use the built-in synth as an explicit electronic target

The WAV assigns Neume's `choir` preset to all four channels, then gives the
registers distinct placement:

| Channel | Voice | Gain | Pan | Reverb send | Filter cutoff |
|---:|---|---:|---:|---:|---:|
| 0 | bass | 0.27 | −0.10 | 0.22 | 3,600 Hz |
| 1 | tenor | 0.23 | −0.28 | 0.27 | 4,600 Hz |
| 2 | alto | 0.22 | +0.28 | 0.27 | 5,400 Hz |
| 3 | soprano | 0.25 | +0.10 | 0.30 | 6,200 Hz |

Every channel uses a 0.07-second attack and 0.55-second release. Lower cutoff
in the bass reduces high-frequency buildup; wider inner-voice panning makes
the four lines easier to inspect; modest reverb connects the sustained
texture. A final transparent normalization places the peak at 0.56.

This preset is a synthesizer, not a model of vocal tracts, vowels, consonants,
divisi, ensemble intonation, or a room. Call the artifact a synthetic-choir
study.

## Write both targets

```rust,ignore
{{#include ../../../../crates/neume-book-tests/tests/satb_counterpoint_tutorial.rs:canticle_render}}
```

Run the complete executable contract:

```text
cargo test -p neume-book-tests --test satb_counterpoint_tutorial -- --nocapture
```

To audition the package-authored source directly with the built-in choir:

```text
cargo run -p neume-cli -- play examples/book/satb-counterpoint/evening-canticle.neu --audio-profile /path/to/studio.toml
```

To keep playable artifacts:

```text
cargo test -p neume-book-tests --test satb_counterpoint_tutorial \
  write_satb_counterpoint_artifacts -- --ignored --nocapture
```

Play or import:

```text
target/book/evening-canticle.wav
target/book/evening-canticle.mid
```

The canonical WAV lasts 31.33 seconds including its three-second release tail.
The reference render measures about −24.5 LUFS integrated and −5.0 dBFS true
peak, leaving comfortable headroom for comparison. MIDI carries tempo,
pitches, channels, velocities, and durations, but it does not embed the
built-in preset or parameter overrides. Assign four contrasting voices or
instruments in a DAW if you want to audit the lines more easily.

## Listen through the score

### 0:00 to 0:13.3: first phrase

Hear the soprano climb from C5 to G5 over the first two bars, then fold back
through F5, E5, and D5. Follow the bass separately: its mostly stepwise and
third-related path should sound like a line, not just a sequence of roots. At
the phrase-ending C major, all parts shorten enough to expose a breath.

### 0:13.3 to 0:26.7: second phrase

The soprano opens at E5 and reaches the piece's A5 high point over F major.
The descent through G5 and F5 leads to a third-inversion G7 color: F remains
in the bass before the final C-major resolution. Listen for whether any inner
voice disappears behind the soprano.

### 0:26.7 to 0:31.3: final hold and tail

The final tonic lasts one whole note. After note-off, the envelopes and reverb
decay without new structural material. This tail belongs to the audio target,
not the sixteen-frame plan.

## Review with score-aware questions

Tests cannot answer these:

- Can each line be sung independently without awkward repeated emphasis?
- Does the A5 climax arrive too abruptly for the intended ensemble?
- Are the four open alto choices melodically convincing, not merely legal?
- Does the bass F under the final G7 clarify or muddy the cadence?
- Would text stress agree with the half-note harmonic rhythm?
- Do the synthetic envelopes conceal parallels or leaps that notation would
  make obvious?

Export or transcribe the selected pitches, sing each line, and ask choral
musicians to review range and breath. Compare primary scores and critical
editions rather than treating a converted corpus file as unquestioned ground
truth. The DCML corpus's own
[documented accidental warning](https://dcmlab.github.io/bach_chorales/)
is a concise example of why editorial provenance matters.

## Extend the architecture, not a flattened style switch

- Leave more alto or tenor anchors open and raise the finite bound knowingly.
- Add a named tendency-tone evaluator instead of putting an exception in the
  tutorial.
- Model phrase and cadence analyses as structural inputs.
- Write a notation materializer that uses the same selected entities and
  correspondences.
- Create a text-underlay target with syllable provenance.
- Build a separate species exercise with `CounterpointSpec::fux`; do not
  rename this chorale exercise “species.”

Each extension keeps tradition-specific ergonomics at the package boundary
while the realization engine remains theory-neutral.

[Previous: select the global path](./03-global-realization.md) ·
[Tutorial overview](./index.md)
