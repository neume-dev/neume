# 2. Hold the Cycle, Derive a Denser Layer

Time budget: about forty minutes.

`Lanterns Across a Fixed Cycle` turns one composed eight-bar skeleton into a
second, brighter stream. The point is not “play the scale faster.” The two
parts share melodic identity, but occupy different densities and registers
while the 32-pulse punctuation remains fixed.

## Research the relationship

Sumarsam's
[Temporal and Density Flow](https://sumarsam.faculty.wesleyan.edu/files/2023/01/4_Temporal_and_Density_Flow.pdf)
explains that temporal flow and density adjustment work together in irama,
and that melodic implications are more essential than the mechanical ratio
alone. More expansive irama can change elaboration, instrumental technique,
duration, mood, and the interaction of the entire ensemble.

Neume's `laya` transform is intentionally narrower. It contracts events within
each active cycle by a rational factor and tiles the result to keep that
cycle's duration fixed. It does not choose an idiomatic instrumental
technique or respond to kendhang.

## Read and play the composition

Canonical file:
[`examples/book/javanese/02-fixed-cycle-density.neu`](https://github.com/aaronstevenwhite/neume/blob/main/examples/book/javanese/02-fixed-cycle-density.neu)

```neume
{{#include ../../../../examples/book/javanese/02-fixed-cycle-density.neu}}
```

Run:

```text
cargo run -p neume-cli -- parse examples/book/javanese/02-fixed-cycle-density.neu
cargo run --release -p neume-cli -- play examples/book/javanese/02-fixed-cycle-density.neu --audio-profile /path/to/studio.toml
```

First follow `middle_line`; it contains rests, unequal activity from bar to
bar, a registral opening in bars 5-6, and a contraction into the final
cadence. Then listen for `dense_line` as a transformed reflection rather than
an independent tune.

## Keep the authored phrase visible

`skeletal_phrase` is a visible eight-bar pattern. Naming it once records a
musical relationship that would disappear if the denser line were copied as
64 unrelated notes.

The middle voice applies only a gentle breathing contour. The denser voice
uses three transformations:

1. `laya(numerator=2, denominator=1)` doubles local event density while each
   meter cycle stays fixed;
2. `transpose(5)` moves the stream by five MIDI keys, one period in the
   five-degree representative tuning table;
3. `phrase(:swell, 8, 0.22)` gives the denser layer its own dynamic arc.

Because the active cycle is one 4/4 bar, the density operation acts locally
in every bar. The eight-bar form does not collapse into two rapid statements
of the whole phrase.

The `transpose` transform works in MIDI-key coordinates. Under `@tuning :slendro`,
five keys traverse the built-in table's five degrees. This is convenient for
the electronic register separation, but should not be mistaken for a
universal Javanese interval measurement.

## Listen to density as orchestration

The lower `harmonic_bell` points, middle `fm_marimba`, and upper `fm_bell`
were selected for separation of attack and decay. Their gain and pan values
keep the derived part bright but not dominant. All three enter the same
damped room at modest levels.

This matters musically: density is not just an event count. A doubled line at
the same loudness, register, and timbre as its source would mask the
relationship. The orchestration makes the layers perceptually distinct.

It is still electronic orchestration. The
[Wesleyan instrument notes](https://sumarsam.faculty.wesleyan.edu/files/2023/01/1_Introduction_to_Javanese_Gamelan.pdf)
describe separate saron-family registers, materials, mallets, and damping
practice. FM presets and stereo panning do not reproduce those facts.

## Compare without deleting the abstraction

Make a scratch copy and temporarily remove `dense_line`. Hear how much open
space the skeleton contains. Restore it and change the ratio to
`numerator=3, denominator=2`. The latter is a software experiment, not a
claim that 3:2 names a Javanese density level.

Do not replace the final line with hand-expanded tokens. Keeping `laya`
visible allows an editor or analysis tool to answer “which voice is derived
at a different density?” The literal result can answer only “which notes are
present?”

## Model boundary

This composition demonstrates:

- a fixed cyclic boundary;
- shared source material at two densities;
- differentiated register, dynamics, and timbre;
- an eight-bar phrase that leaves and returns.

It does not demonstrate a named irama, pathet, cèngkok, kendhang cue, or
instrument-specific garap. Sumarsam cautions against treating balungan as a
supreme principal melody from which every other line is mechanically
derived. The code's derivation is an explicit property of this miniature, not
a theory of all ensemble melody.

[Next: combine the relationships and inspect the irama boundary](./03-tempo-density-and-irama.md)
