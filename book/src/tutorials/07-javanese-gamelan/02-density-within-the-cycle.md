# 2. Hold the Cycle, Change Density

Time budget: about thirty minutes.

You will transform a short MIDI seed with `laya(2, 1)`. The result demonstrates fixed-cycle density: events become twice as dense while the active meter-cycle boundary remains fixed.

## Separate laya from irama

In ordinary discussion, *laya* concerns temporal pace. *Irama* in Javanese gamelan is not simply another word for BPM. Sumarsam's [discussion of time and irama](https://sumarsam.faculty.wesleyan.edu/files/2023/01/2_Theorizing_About_Music.pdf) describes temporal density as guided by kendhang and connected to transitions, elaboration, playing technique, musical length, and mood. A change of irama may involve gradual slowing or speeding followed by a density change in elaborating instruments.

Neume's `laya` lens has a narrower technical contract. For `laya(num, den)`, it contracts local event timing by `den / num` and tiles the contracted material to fill the same cycle. With `laya(2, 1)`, one source traversal becomes two denser traversals inside a fixed cycle. It does not listen to a kendhang, negotiate with other performers, change cèngkok, or infer a Javanese irama level.

The lens name points toward a musical concern, but its implementation is a rational density transformation. The tutorial keeps both statements visible.

## Write the canonical program

Canonical file: [`examples/book/javanese/02-fixed-cycle-density.neu`](https://github.com/aaronstevenwhite/neume/blob/main/examples/book/javanese/02-fixed-cycle-density.neu)

```neume
{{#include ../../../../examples/book/javanese/02-fixed-cycle-density.neu}}
```

Validate it:

```text
cargo run -p neume-cli -- parse examples/book/javanese/02-fixed-cycle-density.neu
```

The variable name is carefully chosen. `balungan_seed` says that the sequence occupies the source position in this software exercise. It does not certify those equal-tempered MIDI pitches as a balungan from a named gendhing.

## Trace the transformation

The source contains eight evenly spaced events. The lens receives numerator 2 and denominator 1. Its fixed-cycle mode:

1. scales event positions and durations by one half;
2. keeps the first tile anchored at the cycle anchor;
3. copies the contracted tile until the output cycle is filled;
4. leaves the enclosing span unchanged.

The practical invariant is more important than the arithmetic: the active meter-cycle boundary does not drift when density changes. This lets a `laya` voice align in time with a punctuation voice when both occupy the same declared span. It does not mean that the two lenses share one registered `CycleForm`: `laya` uses the voice's active meter cycle, while a named `punctuate` call installs its own registered cycle and fits that cycle to the span. The alignment is temporal, not object identity. If every elaboration silently changed its duration, structural punctuation and melodic material would cease to line up at the shared span boundaries.

Try reading the voice from right to left. `laya(2, 1)` is not a descriptive tag attached after scheduling. It is a lens through which the source pattern is transformed. The pipe expresses an explicit relationship between source and result.

## Why the seed is not “the melody”

Sumarsam's [balungan chapter](https://sumarsam.faculty.wesleyan.edu/files/2023/01/2_Theorizing_About_Music.pdf) reviews a historical shift in analysis. Earlier scholarship often treated balungan as the principal melody from which other parts were derived. Later work shows a more complex picture: proper melodic direction may exceed the register of any single instrument, and the construction and interpretation of balungan involve collective knowledge. Sumarsam calls balungan important for discussion and learning while warning against reifying its supremacy.

That warning applies directly to code. A variable makes a sequence easy to reuse, but reuse does not prove musical derivation. `laya` only changes timing. It knows nothing of melodic direction, pathet, register, instrument idiom, or garap. The output is therefore a density-transformed event stream, not an automatically elaborated Javanese part.

## Explore ratios without deleting the abstraction

After validating the canonical file, copy it to a scratch path and change `laya(2, 1)` to `laya(3, 2)`. The lens accepts positive integer ratios, so the scheduler can represent a non-integer density relationship without rounding it to an integer number of copies.

Keep the experiment out of the canonical example unless you can explain the musical reason for the ratio. The point is not that 3:2 has a special Javanese meaning here. The point is that the existing abstraction can preserve rational relationships and the cycle anchor.

Avoid replacing the lens with a 16-note literal. A literal may sound identical in this tiny case, but it discards the relationship “this pattern is a density transformation of that seed.” The relationship is what a later analysis, UI, or transformation can inspect.

## Model boundary checklist

Before describing the output, ask:

- Did the code choose an ensemble-specific sléndro or pélog tuning? No.
- Did it choose a pathet or authenticated melodic material? No.
- Did a kendhang cue the change? No.
- Did elaborating instruments change technique in response? No.
- Did the cycle duration stay fixed while event density increased? Yes.

The final answer is the claim the example can support.

## Listen for interaction, not just speed

When studying a performance, do not listen only for “more notes.” Sumarsam explains that irama changes can alter a piece's duration, instrumental and vocal embellishment, playing technique, and mood. His examples connect kendhang style with changes in gendèr and bonang technique. The density ratio visible in this program is one coordinate in a larger performance system.

That larger system is a productive target for future Neume abstractions. For example, a transition object could coordinate a tempo curve, density transformations for several roles, and a cue event while preserving cycle anchors. The correct extension would wire those concerns together. It would not erase `laya` and replace it with a pile of expanded notes.

[Next: pair density with a tempo directive](./03-tempo-density-and-irama.md)
