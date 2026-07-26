# 3. Shape a Complete Gongan

Time budget: about fifty minutes.

`Returning Light` is the final Javanese-informed miniature. It coordinates a
registered gongan, a low outline, a medium skeleton, a density-derived upper
part, and a separately composed melodic-direction voice. The arrangement
brightens through bar 6, then makes room for the return.

## Begin with what irama actually asks of an ensemble

Sumarsam's
[Temporal and Density Flow in Javanese Gamelan](https://sumarsam.faculty.wesleyan.edu/files/2023/01/4_Temporal_and_Density_Flow.pdf)
describes transitions as process. Kendhang leads gradual changes; elaborating
instruments adjust density and technique; melodic configuration, length,
texture, and mood can change. His listening guide to *Ladrang Pangkur*
describes bonang moving from pipilan to animated imbal and gendèr changing
playing style as the ensemble enters a more expansive irama.

The same chapter explicitly says that instrument interaction is the heart of
gamelan playing. That is why this final example adds an independent,
intermittent `melodic_direction` voice instead of treating the density-derived
line as the entire composition.

## Read and play the finished composition

Canonical file:
[`examples/book/javanese/03-cycle-and-tempo-study.neu`](https://github.com/aaronstevenwhite/neume/blob/main/examples/book/javanese/03-cycle-and-tempo-study.neu)

```neume
{{#include ../../../../examples/book/javanese/03-cycle-and-tempo-study.neu}}
```

Run the exact playback command:

```text
cargo run --release -p neume-cli -- play examples/book/javanese/03-cycle-and-tempo-study.neu
```

For a file render:

```text
cargo run --release -p neume-cli -- play examples/book/javanese/03-cycle-and-tempo-study.neu --output /tmp/returning-light.wav
```

Listen for four events:

1. the low line establishes the breadth of the form;
2. the middle line begins with incomplete gestures rather than a scale;
3. upper density and melodic anticipation accumulate toward bar 6;
4. activity contracts before the final boundary.

## Follow the transformations

`skeletal_phrase` and `answering_phrase` are independent eight-bar patterns.
The first is sparse and cyclical. The second begins late in many bars, rises
above the skeleton, pauses, and answers its contour without continuously
doubling it.

The `elaboration` pipeline preserves the shared-source relation:

- `laya(2/1)` doubles density within each bar;
- `transpose(5)` places the result one representative tuning period higher;
- `phrase(:swell, ...)` shapes velocity;
- `irama(2)` contributes Neume's global hold-shaped tempo factor.

The file starts at 44 BPM, and the current scheduler's factor produces an
88-BPM transport. Every voice shares that transport. The transform does **not**
produce a gradual transition, named irama level, kendhang cue, or change of
instrumental technique.

Never translate `irama(2)` as “irama dadi” or “irama wilet.” The API records a
numeric tempo directive. Documented named levels concern ratios and
interactions among basic pulse, melodic skeleton, elaboration, drumming,
technique, and repertorial possibility. A multiplier alone lacks that
information.

## Inspect the sound design

The electronic roles use:

- `harmonic_bell` for low decaying points;
- `fm_marimba` for an articulate middle;
- `fm_bell` for the denser upper reflection;
- `soft_lead` for a quieter, more sustained directional strand.

The leader's cutoff receives a slow normalized LFO. `depth=0.12` and
`center=0.42` are normalized control values which the runtime rescales to the
patch field's frequency range. The motion is subtle and independent of pitch.
Static gain and pan values preserve transparency. A shared damped reverb
creates depth, with the leader sent more strongly than the middle line.

These are useful electronic choices precisely because their claim is
limited. They do not recreate rebab bowing, bronze spectra, mallet technique,
paired damping, a pendhapa acoustic, or ensemble tuning.

## Relate the code to the sources

Sumarsam's
[theory discussion](https://sumarsam.faculty.wesleyan.edu/files/2023/01/2_Theorizing_About_Music.pdf)
divides instrument functions by melodic elaboration, abstraction, mediation,
formal punctuation, and temporal leadership, while repeatedly emphasizing
interconnection. The source file mirrors those categories as separate
inspectable streams. It does not claim that the streams contain their
documented idioms.

The Smithsonian's
[Javanese Gamelan Music](https://asia.si.edu/explore-art-culture/audio/javanese-gamelan-music/)
provides the necessary reality check. Compare its 32-beat ladrang recording
with the render. Hear the real ensemble's tuning, decay, density, collective
placement, and differentiated instruments. The gap is not a rendering bug;
it is the boundary between a compositional software tutorial and learning a
tradition.

## Completion and next design step

The piece succeeds pedagogically if the final return feels prepared by
register, thinning, and formal punctuation, not merely because the last pitch
is low.

A stronger Neume model should coordinate a tempo curve, density relations,
role-specific technique changes, and a boundary cue while retaining the
existing `punctuation`, `laya`, cycle, and tempo-directive abstractions. It
should also add sourced pathet-aware melodic material in collaboration with
practitioners. The present composition makes those missing pieces explicit
without collapsing them into a fictional `gamelan()` preset.
