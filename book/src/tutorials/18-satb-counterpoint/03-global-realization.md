# Select and materialize one global path

Time budget: about thirty minutes.

The plan is finite, but it does not select a sonority by itself. Build the
typed plan, apply a registered transformation, and request its package-owned
realizer:

```neume
{{#include ../../../../examples/book/satb-counterpoint/evening-canticle.neu:canticle_realization}}
```

## Follow the request boundary

`satb_plan` validates frames, ranges, anchors, the rule family, the exact
motion weight, and the finite candidate bound. The zero-semitone `transpose`
is deliberately audible as no change, but it proves that the registered
typed transformation participates in elaboration. A nonzero value transposes
frames, ranges, palette, and anchors together.

`realize(canticle, with=satb(), seed=...)` crosses the same generic boundary
used by other theory packages. For each position, the counterpoint adapter
creates:

1. one abstract harmony entity;
2. a finite structural region;
3. an authored, prescriptive counterpoint analysis;
4. a typed total deterministic transform term;
5. the plan's hard and soft realization policy;
6. abstract-to-concrete anchors for every fixed voice note at that position;
7. a deterministic seed path and structural provenance.

The requests do not contain MIDI events. Anchors point from the abstract frame
entity to concrete pitch-bearing voice entities in the counterpoint model.
This lets the generic engine enforce identities without learning what
“soprano” means.

## Register existing abstractions

The package implementation calls `CounterpointPlan::register_with`, wiring
three existing adapters:

- the bounded SATB candidate generator;
- the named rule-set projection as a hard evaluator;
- the exact whole-transition motion evaluator as a soft policy.

The tutorial does not enumerate chords in its own search loop and does not
reimplement parallel-fifth detection. If you need a new rule interpretation,
add a named evaluator or rule set and retain its identity in the policy.

The candidate bound is 4,096 per layer. A bound makes resource use explicit;
it also makes a verification claim finite. It is not proof that every
theoretically possible voicing was considered. Larger open ranges and fewer
anchors may require a more discriminating generator, staged constraints, or a
higher bound.

## Search the progression, not sixteen isolated chords

`RealizationEngine::realize(&requests)` evaluates a layered graph. Every
candidate after the first contains a complete four-voice history. Hard checks
can reject that history; soft costs accumulate across its transitions. The
winner is therefore one coherent path through the entire exercise.

The tutorial asserts:

- sixteen selections and fifteen transitions;
- the final candidate history equals the sixteen selected sonorities;
- every authored anchor survives at its voice and position;
- each transition records four correspondence branches, one per stable voice;
- generated candidates outnumber selected candidates;
- hard rules reject at least one explored candidate;
- at least one transition is evaluated.

Those assertions prevent an accidental regression to “take the first chord
shape.”

## Why correspondence matters

A transition records four branches:

```text
bass(previous)     → bass(current)
tenor(previous)    → tenor(current)
alto(previous)     → alto(current)
soprano(previous)  → soprano(current)
```

That structure is stronger than sorting two pitch arrays and assuming nearest
notes correspond. It preserves voice identity through unisons and repeated
pitches. Future materializers can attach text, articulation, breath, or
instrument assignments to the branch identities without reverse-engineering
them from MIDI channels.

## Materialize only after selection

`CounterpointMaterializer::new(960, 76)` converts one finalized frame to four
MIDI events. It retains:

- channel 0 for bass;
- channel 1 for tenor;
- channel 2 for alto;
- channel 3 for soprano;
- one provenance row for every event.

The generic scheduler retains the materializer's structural channel
cardinality instead of flattening the parts onto one bus channel. It shifts
each materialized frame to its structural position and merges the frames into
the `ensemble` voice. At this stage all notes have a neutral half-note duration
and velocity. The next chapter deliberately changes those target properties
without changing the selected structure.

## Inspect a result in your own test

Use source-provenance inspection from the CLI:

```text
neume inspect source-provenance examples/book/satb-counterpoint/evening-canticle.neu --binding realized --detail expanded
```

Compare the four open alto positions. Then change one harmonic frame or
motion weight and rerun. A changed note should still satisfy ranges, anchors,
and the named hard rule family.

Do not copy the printed notes back into four ad hoc MIDI arrays unless you
intend to take authorship of them. Keeping the plan preserves the derivation
and lets later policy changes produce a new inspectable result.

[Previous: express anchors and rules](./02-anchors-and-rules.md) ·
[Next: shape and render the target](./04-render-and-listen.md)
