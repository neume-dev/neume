# 1. Compose Toward the Gongan Boundary

Time budget: about forty minutes.

You will play an eight-bar electronic miniature whose 32 quarter-note pulses
form one registered gongan. The musical exercise is to hear a destination:
three melodic layers depart, broaden, thin, and return while the punctuation
keeps the cycle legible.

## Listen for a hierarchy, not a drum loop

The Smithsonian's notes for
[*Ladrang Sri Widada*](https://asia.si.edu/explore-art-culture/audio/javanese-gamelan-music/)
describe a 32-beat gongan closed by gong ageng and subdivided by smaller
gongs. Sumarsam's
[theory chapter](https://sumarsam.faculty.wesleyan.edu/files/2023/01/2_Theorizing_About_Music.pdf)
places gong ageng, kenong, kempul, kethuk, and kempyang at the ensemble's
lowest density level, where they delineate form. “Colotomic” is a useful
Western analytical term, not a complete indigenous theory.

Keep that distinction in mind: `punctuation(:colotomy_gendhing)` is a
registered computational model of nested formal points. It is not a generic
percussion groove and not a transcription of a named gendhing.

## Read and play the composition

Canonical file:
[`examples/book/javanese/01-colotomic-cycle.neu`](https://github.com/aaronstevenwhite/neume/blob/main/examples/book/javanese/01-colotomic-cycle.neu)

```neume
{{#include ../../../../examples/book/javanese/01-colotomic-cycle.neu}}
```

Validate, then play:

```text
cargo run -p neume-cli -- parse examples/book/javanese/01-colotomic-cycle.neu
cargo run --release -p neume-cli -- play examples/book/javanese/01-colotomic-cycle.neu
```

On the first pass, follow only the lowest punctuation. On the second, follow
the middle four-note-per-bar line. On the third, notice how the high voice
usually enters after the bar has begun and withdraws before the final
boundary.

## Trace the form

`@bars 8` gives the punctuation constructor an eight-bar span. Its registered
32 phases therefore land on 32 quarter-note positions. Phase zero is the
cyclic anchor: computationally it opens the traversal, while perceptually it
also represents the close reached from the preceding traversal.

The three pitched layers have different jobs:

| Electronic voice | Composed relationship |
| --- | --- |
| `low_skeleton` | one low attack per bar; an eight-point outline |
| `middle_skeleton` | a one-octave, medium-density path with varied contour |
| `high_anticipation` | delayed entries, gaps, and approaches in the upper register |

The middle line avoids scalar exercise logic. Its contour revisits tones,
changes direction, opens its range in bars 5-6, and contracts into the final
48. The high line does not double it continuously. It appears intermittently,
often late in the bar, creating expectation before dropping out at the end.
The low line makes the return physically obvious without claiming to be an
authenticated slenthem part.

This stratification follows Sumarsam's distinction among low-density formal
instruments, balungan-bearing instruments at a medium density, and
higher-density mediating or elaborating parts. It does **not** assert that
these newly composed MIDI lines implement the idioms of slenthem, saron, or
bonang. His account emphasizes that each instrument has its own range and
musical idiom and that the dynamic interaction among parts is central.

## Hear the phrase shape

The `phrase` transforms change velocity without rewriting notes:

- `:breathe` lets the low outline gently enter and leave;
- `:swell` carries the middle and high layers toward a later peak;
- the final high-register silence clears space around the return.

This is a better listening cue than a uniform stream of notes. It also
preserves the pattern as authored material and the dynamic shape as a
separate, inspectable transformation.

## Hear the electronic orchestration honestly

The presets are selected by role:

- `fm_bell` gives the low points a rounded, decaying attack;
- `fm_marimba` keeps the middle line articulate;
- `fm_bell_chain` makes the sparse upper anticipations distinct;
- the kit realizes the registry's named stroke bindings.

Static `gain` and `pan` parameters prevent every line from occupying the same
place. A short damped reverb receives different send levels: the upper bell
is somewhat wetter, while the middle line remains clearer.

These choices are synthesis decisions, not acoustic emulation. Sumarsam's
[instrument introduction](https://sumarsam.faculty.wesleyan.edu/files/2023/01/1_Introduction_to_Javanese_Gamelan.pdf)
describes instrument-specific construction, registers, mallets, and damping.
The built-in synth supplies none of those, and the tuning table does not
represent a particular ensemble.

## Inspect the abstraction

Run:

```text
cargo run -p neume-cli -- genres punctuations show colotomy_gendhing
```

The registry, rather than 32 copied hit tokens, owns the formal phase map.
That matters because tools can inspect and eventually visualize the
relationship. The melodic patterns remain independent because the registry
answers **where formal strokes occur**, not **what melody belongs there**.

## Completion check

You have succeeded when you can anticipate the final return without counting
every note. If you hear only four unrelated tracks, replay the punctuation
alone, then add the low, middle, and high layers in that order.

Do not call the result a ladrang or gendhing. It lacks authenticated melodic
material, pathet, kendhangan, garap, ensemble tuning, vocal layers, and
performance context. It is an original electronic composition organized by a
limited 32-pulse model.

[Next: hold the cycle and derive a denser layer](./02-density-within-the-cycle.md)
