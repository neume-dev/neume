# Compose a directional Yaman listening study

We'll use a fifty-second phrase to hear how a melodic line establishes
a pole, approaches it, and leaves it. We can describe that direction
with six movements. First establish the pole, then write a characteristic
approach, dwell, ascend, return, and cadence. A sustained reference
texture gives you something to listen against as the lead moves.

The lesson is about directional melodic structure. It uses one deliberately
bounded, pedagogical model of rāga Yaman because the package grew out of the
workspace's researched Hindustani tutorial. It does **not** claim that a Rust
type, a short route, or a synthesized rendering can authenticate rāga
performance.

You will use the concise package notation while retaining five existing
abstractions:

- `DirectionalFramework<22>` retains directional pitch carriers, named poles,
  characteristic gestures, register bands, and cadences;
- `MelodicPosition` keeps degree and register together, so low Ni and middle
  Ni do not collapse into one pitch class;
- `MelodicRoute` retains phrase movements and their boundaries;
- `analyze_route` projects those movements into shared Neume entities,
  relations, hierarchical regions, and a prescriptive analysis without
  flattening them to notes first;
- the generic package realization boundary materializes fixed MIDI while
  preserving framework, movement, register, cadence, and approximation
  evidence.

## Why a scale is insufficient

*The Raga Guide* describes rāga as a dynamic tonal framework between scale and
tune, distinguished by order, hierarchy, intonation, ornament, duration, and
approach. Its Yaman account notes the importance of Ga and Ni, frequent
omission of Sa and Pa in ascent, and sustained phrase endings on Pa and Sa.
The broader
[Garland Encyclopedia account of Hindustani rāga](https://music.arts.uci.edu/abauer/148_2018/readings/Hindustani%20Raga_India_Garland.pdf)
similarly emphasizes that ragas sharing pitch content remain distinct through
motives, emphasis, and melodic identity.

That is why this tutorial never asks a random walk to “play the Yaman scale.”
Pitch membership is only one validation layer. The route must also:

- arrive at declared poles;
- respect the direction claimed by a traverse;
- instantiate named interval contours;
- remain in its declared register band;
- end a cadence on its pole with its required suffix.

## What is intentionally approximate

The package places Sa, Re, Ga, tivra Ma, Pa, Dha, and Ni at steps
`0, 4, 7, 11, 13, 17, 20` of an equal 22-step octave. This is a software
coordinate system inherited from the earlier tutorial. It is not a claim that
Hindustani intonation is universally 22-EDO.

*The Raga Guide* explicitly warns that pitch is not absolute and that
intonation varies by rāga and musician. Its
[notation and Yaman excerpt](https://music.arts.uci.edu/abauer/6.2/readings/Raga_Guide_Yaman.pdf)
also stresses that linkage and embellishment between tones can be as important
as steady tones. Our fixed equal-step endpoints, generic glides, and gentle
vibrato preserve none of that performer-specific nuance.

The framework's labels `Primary` and `Secondary` are intentionally
tradition-neutral internal roles. The built-in Yaman package documents Ga and
Ni, but it does not assert that its five-value `PoleFunction` enum is a complete
translation of vādī, samvādī, nyās, or any musician's account.

## Follow the tutorial

1. [Inspect the directional framework](./01-framework-not-scale.md)
2. [Shape six phrase movements](./02-route-and-gesture.md)
3. [Project and diagnose without flattening](./03-structure-and-diagnostics.md)
4. [Render and hear the complete route](./04-render-and-listen.md)

The main source fragments are included from
`examples/book/directional-yaman/pedagogical-opening.neu`. The architecture
sections also include lower-level Rust checks from
`crates/neume-book-tests/tests/directional_modal_tutorial.rs`.

Run both executable contracts before starting:

```text
cargo test -p neume-book-tests --test directional_modal_dsl_tutorial
cargo test -p neume-book-tests --test directional_modal_tutorial
```

## Research and listening trail

Read and listen before treating the model as musical knowledge:

- Suvarnalata Rao, Wim van der Meer, and Jane Harvey,
  [the notation, structural introduction, and Yaman excerpt from *The Raga Guide*](https://music.arts.uci.edu/abauer/6.2/readings/Raga_Guide_Yaman.pdf),
  with transcriptions by Henri Tournier;
- Bonnie C. Wade,
  [“Rāga: Hindustani rāga”](https://music.arts.uci.edu/abauer/148_2018/readings/Hindustani%20Raga_India_Garland.pdf),
  for a careful account of scale, motive, hierarchy, performance, and the
  limits of analytical categories;
- the Darbar Arts Culture and Heritage Trust's
  [Yaman guide and linked performances](https://darbar.org/raga/yaman/),
  especially its named `n R G`, `n R S`, and `P G R` phrases;
- the UCI course
  [outline of Hindustani instrumental form](https://music.arts.uci.edu/abauer/148_2018/readings/Outline_Hindustani_music.pdf),
  for register-led unfolding and the distinction between unbound and measured
  sections.

These sources disagree or qualify one another on some details, as living
traditions do. The package encodes a cited, finite teaching example, not a
single authoritative grammar.

## Model boundary

The study does not model a gharānā, guru-śiṣya transmission, intonation learned
from a performer, bandish or gat, tāl, bol, laykārī, improvisational
development, ornament vocabulary, breath, instrumental technique, or
audience-facing aesthetic judgment. It should be evaluated as executable
software documentation and a prompt for informed listening, not as a
substitute for learning the tradition from musicians.
