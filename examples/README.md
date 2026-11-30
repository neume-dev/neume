# Find a Neume example

If you want to hear how a score comes together, start with the book.
For instance, the first track adds the kick, snare, hats, and bass
in separate steps. Try each edit as you read, then compare your file
with the four-bar score. For a finished piece, try the longer
D Dorian microhouse arrangement or the movements of *Night Axis*.
[Book scores](book/README.md) ·
[Short first track](book/foundations/02-first-track.neu) ·
[Compositions](compositions/README.md)

If you already have a score and want to see how a particular
declaration works, open one of the small examples. To check its
syntax and imports, pass it to `neume parse --json`. Without
`--json`, `parse` also tries to schedule the result. Some examples
give you an intentional scheduling diagnostic so you can see
where a valid expression needs a different context.

```sh
neume parse examples/small/voices/voice_simple.neu
neume parse examples/small/voices/voice_simple.neu --json
```

## Isolate one part of the language

| What you're writing | Small examples |
| --- | --- |
| Tempo, tuning, click, count-in, and MIDI clock | [Directives](small/directives/) · [Tempo ramp](small/directives/tempo_ramp.neu) |
| A synth, plugin, or device route | [Buses](small/bus/) · [Channel and bus attributes](small/bus/bus_attrs.neu) |
| A pattern with a destination | [Voices](small/voices/) · [Written pitches](small/voices/pitch_atoms.neu) |
| A fixed arrangement or a launchable loop | [Sections and loops](small/sections/) · [Arrangement with loops](small/sections/section_and_loops.neu) |
| A reusable transform or bridge | [Transforms](small/transforms/) · [Pattern input and pipeline](small/transforms/transform_short_in.neu) |
| A group, send, control surface, or MIDI input | [Routing](small/routing/) · [Send and return](small/routing/send_decl_route.neu) |
| Interpretations of pitch or rhythm and imported vocabulary | [Theory and imports](small/theory/) · [Modules](modules/README.md) |
| Movement of a synth or mixer parameter | [Modulation and automation](small/mod-and-automation/) · [Ramp expression](small/mod-and-automation/automate_expr.neu) |
| A name, value, branch, or weighted choice in an expression | [Expressions](small/expressions/) · [Weighted choice](small/expressions/weighted_choice.neu) |
| Branching performance and improv | [Effects and kernels](small/effects/) · [Branch and commit](small/effects/effects_branch_commit.neu) |
| A new record, cue, scene, or scope | [Structure declarations](small/structure/) · [Cue and handler](small/structure/cue_demo.neu) |
| A drum kit or percussion voice | [Drum examples](small/drums/) · [Per-voice modulation](small/drums/drums_per_voice_mods.neu) |

## Try a musical operation

These scores stay short enough to read the relation between the
source and the result. For instance, run the row example and
compare it with the same operations in 24-EDO.

| To hear or inspect | Scores |
| --- | --- |
| Pulse placement and grouping | [Aksak](aksak.neu), [clave](clave.neu), [colotomy](colotomy.neu), [Euclidean 5 in 16](euclid_5_16.neu), [teental theka](theka_teental.neu) |
| How parts fit inside a pulse | [Interlocking](kotekan.neu), [displaced groove](groove_dilla.neu), [phase process](piano_phase.neu), [density in a cycle](book/javanese/lesson-02-density.neu) |
| Frames and articulation | [Dorian](modal_dorian.neu), [Rast](modal_rast.neu), [Yaman](modal_yaman.neu), [ornament model](gamaka.neu) |
| Transformations and figuration | [Tonal walk](gis_walk.neu), [walking bass](walking_bass.neu), [row operations](row.neu), [row operations in 24-EDO](row_24edo.neu), [modular sieve](sieve.neu) |
| Selecting and checking possible notes | [Contour objective](objective_contour.neu), [constraint solving](solve.neu), [refinement chain](refinement_chain.neu), [parallel-fifths diagnostic](parallel_fifths.neu) |

## Send a score to another host

Try *Cycle Flower* or *Yaman in Teental* in a DAW, Max, JUCE,
or VCV Rack. The Pure Data and SuperCollider examples show OSC
in both directions, while the Prophet-5 fugue uses an installed
VST3. Follow the instructions for the host and audio device you
have. If you're working in a browser, the two Chromium examples
give you runnable tests for the renderer and storage.
[Integration examples](integrations/README.md) ·
[AudioWorklet renderer](audio-worklet/README.md) ·
[Browser storage](browser-storage/README.md)

## Reproduce a regression check

The parser smoke score puts many DSL surfaces in one file. Use
it to see how their syntax fits. The files in `golden/` pair
scores with reference audio. For instance, you can compare
`synth_with_send.neu` with `synth_with_send.wav` when you're
working on send effects.
[Parser smoke score](smoke/full_surface.neu) ·
[Reference renders](golden/)
