# Select one globally coherent keyboard path

Time budget: about twenty-five minutes.

A chord has many playable keyboard placements. Selecting the nearest shape at
each bar greedily can create a locally plausible move that traps a later bar
in a poor register or spacing. `KeyboardVoicingPlan` instead describes the
candidate family for the whole progression.

```rust,ignore
{{#include ../../../../crates/neume-book-tests/tests/tonal_jazz_tutorial.rs:global_keyboard_plan}}
```

The request says:

- keep every note between C3 (MIDI 48) and E6 (MIDI 88);
- use four-note drop-2 textures;
- do not add a doubling when four distinct chord members are available;
- retain the package default preference for common tones;
- enumerate at most twenty-four candidates per bar;
- keep timing out of the structural request for now.

## Drop-2 is a candidate family, not a magic jazz switch

Neume's `Drop2` enum lowers the second-highest member of a close-position
candidate by an octave, then validates range and ordering. That is a useful
keyboard texture, but real pianists mix shells, rootless voicings, spreads,
clusters, quartal structures, upper structures, melody harmonization, and
instrument-dependent spacing.

Berklee's
[piano-voicing guide](https://online.berklee.edu/takenote/basic-piano-voicing-techniques/)
emphasizes thirds and sevenths, smooth voice leading, and balanced placement
while allowing tensions. The package's finite candidates and costs make those
priorities explicit and inspectable. They are one policy interpretation of
that advice, not a transcription of a teacher or player.

## Register once, search once, materialize later

```rust,ignore
{{#include ../../../../crates/neume-book-tests/tests/tonal_jazz_tutorial.rs:afterglow_keyboard}}
```

`register_keyboard_runtime` wires four existing abstractions:

1. a bounded candidate generator;
2. hard evaluators for range and any requested top line;
3. exact soft costs for voice displacement, common tones, and spacing;
4. a provenance-aware MIDI materializer.

The generic `RealizationEngine` sees all twenty-four candidate layers before
selecting a path. Its summary proves that it generated more than one candidate
per bar and evaluated cross-bar transitions. The tutorial then finalizes each
selection and materializes its four concrete note entities.

The selected pitches are reused as the comping voicings. Their three rhythmic
attacks per bar are a later target projection; global search never needs to
know about a ride cymbal or a synth patch.

## Why the melody is not a hard top-line constraint

`KeyboardVoicingSpec` can require an exact or pitch-class top line. That is
appropriate when the voicing itself harmonizes a melody. *Afterglow* instead
gives the electric-piano comping and written melody separate roles and
registers. Encoding every melody pitch into one shared `TopLine` field would
collapse two ensemble parts and make their rhythmic independence impossible.

For a solo-piano arrangement, build position-specific voicing requests or a
melody-harmonization layer rather than deleting the top-line abstraction.

## Inspect the result

The executable test checks:

- twenty-four selected voicings;
- four ascending pitches per voicing;
- every pitch inside the requested range;
- more generated candidates than selected candidates;
- at least one evaluated transition;
- output provenance from each finalized materialization.

Those are software claims. Whether the selected path sounds balanced still
requires listening, register comparison, and ideally review by a pianist.

[Previous: author the form](./01-chords-and-form.md) ·
[Next: turn harmony into an ensemble](./03-figuration-and-groove.md)

