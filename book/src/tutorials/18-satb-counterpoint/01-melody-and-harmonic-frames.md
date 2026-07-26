# Write melody and harmonic frames

Time budget: about twenty minutes.

Start with the harmonic opportunities at sixteen structural moments. Do not
start by building sixteen fixed MIDI chords.

```neume
{{#include ../../../../examples/book/satb-counterpoint/evening-canticle.neu:canticle_frames}}
```

Each `frame([...])` constructs a prescribed, nonempty set of normalized
12-EDO pitch classes. The package checks the value while elaborating the
source. It answers one narrow question:

> Which pitch classes may the four voices use in this frame?

It does not decide inversion, doubling, register, voice assignment, rhythmic
duration, or timbre. For example, `[2, 5, 7, 11]` makes D, F, G, and B
available for G7. A selected candidate may place F in the bass at the final
dominant. The pitch-class frame remains G7 material; the voice placement
records the concrete inversion.

## Hear two four-bar phrases

At two frames per bar, the first phrase is:

```text
bar 1     C       G7
bar 2     C       G
bar 3     Dm      Am
bar 4     G       C
```

The soprano rises C5-D5-E5-G5, turns through F5 and E5, then descends D5-C5.
That contour supplies an audible question and return. The second phrase
reopens on E5, reaches A5 over F major, and descends to C5 through the final
G7-C cadence.

The progression deliberately uses common diatonic materials. Its individuality
comes from the complete combination of line, bass inversion, inner-voice
motion, rhythm, dynamics, and target sound, not from an exotic chord label.

## Keep pitch-class membership honest

`frame` rejects an empty collection and any value outside `0..12`. Later,
`satb_plan` verifies every authored anchor against the frame. For example,
this invalid fragment is rejected during elaboration:

```neume,ignore
bad = satb_plan([frame([0, 4, 7])], ranges=domains, anchors=[anchor(:soprano, 0, 74)], rules=:chorale)
```

If `bad` is attached to that C-major frame, plan construction returns
`CounterpointError::AnchorOutsideHarmony`. The error occurs before candidate
search. This is a local contradiction, not a mysterious “no solution” after
several seconds of generation.

## Prescribed is not inferred

The package also provides `inferable_frame()`. In that mode,
the finite pitch palette comes from `CounterpointSpec::inference_palette`, and
the selected four voices determine the frame's reported pitch classes.
Inference is useful when the lines are primary and harmonic labels should be
derived later.

Use `Prescribed` here because the exercise begins with an authored homophonic
route. Do not use `Inferable` merely to silence an anchor error: change the
frame, change the note, or state that harmony is genuinely open.

## Compare the representation with research data

The DCML corpus format keeps
[notes and harmonic annotations in separate tables](https://dcmlab.github.io/bach_chorales/introduction).
Neume's types make a parallel separation inside a composition:

| Question | Tutorial type |
|---|---|
| permitted harmonic collection | `frame` or `inferable_frame` |
| authored pitch in a named voice | `anchor` |
| complete selected sonority | `CounterpointCandidate::notes` |
| pitch classes found in that sonority | `inferred_harmony` |
| sounding note and channel | `MidiEvent` after materialization |

This is not a claim that DCML's schema and Neume's model are equivalent. It is
a practical comparison: retaining distinctions makes provenance and
correction possible.

## Try one controlled change

Change frame 11 from F major `[0, 5, 9]` to D minor `[2, 5, 9]`. The authored
A5 soprano remains legal, but the fixed bass F3 and inner scaffold may make
the complete path impossible or select a different result. That is useful
feedback. A harmonic edit has consequences across voices.

Restore F major before continuing so your artifact matches the tested
listening guide.

[Previous: tutorial overview](./index.md) ·
[Next: express anchors and rules](./02-anchors-and-rules.md)
