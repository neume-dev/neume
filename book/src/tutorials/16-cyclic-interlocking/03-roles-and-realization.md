# Split roles and realize the whole ensemble

Time budget: about twenty-five minutes.

Build one ensemble-role operation and close the plan.

```neume
{{#include ../../../../examples/book/cyclic-interlocking/cycle-flower.neu:cyclic_roles}}
```

The `EnsembleOp` has two leaves:

```text
kotekan
├── polos
└── sangsih
```

The concrete role vector must follow that exact leaf order. Polos owns even
phases; sangsih owns odd phases:

```text
phase     0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15
owner     P S P S P S P S P S  P  S  P  S  P  S
```

The builder proves:

- no role repeats a phase;
- no phase is owned by two roles;
- all sixteen base phases are covered;
- both density levels preserve disjoint realized attacks;
- role names and order match the ensemble operation;
- the pointed anchor has a boundary stroke.

## Scope the tradition-specific names

Vitale describes kotekan players as taking complementary subsets of a total
rhythmic matrix, but those subsets are not restricted to alternating single
notes. They can contain groups of two or three and participate in named
figuration types with melodic rules.

Our even/odd split is deliberately elementary. `polos` and `sangsih` make the
research relation visible; they do not certify that the implemented figure is
an idiomatic instance of either part.

If the software later gains a researched kotekan package, it should layer
named derivation rules, damping, convergence points, instrument layout, and
provenance over the generic `ComplementaryRole` seam.

## Keep punctuation independent

The plan declares two additional roles:

- `cycle-gong` at phase zero, level two;
- `midpoint-marker` at phase eight, level one.

They repeat across the entire 23,040-tick span. Their MIDI channels and pitches
are concrete adapter coordinates. The generic boundary value itself records
role, phase, and level.

This original punctuation scheme is not presented as the colotomic plan of a
named Balinese composition. It exists to make the pointed cycle and its two
groups audible.

## Select all parts globally

```neume
{{#include ../../../../examples/book/cyclic-interlocking/cycle-flower.neu:cyclic_realization}}
```

One realization request contains two abstract sources:

1. the composite interlocking source;
2. the abstract boundary source.

The finite generator proposes one complete candidate. Its standard
correspondence splits those sources into:

- two complementary-role entities;
- two boundary-role entities.

The target capability must support all four parts together. A backend with
capacity three is rejected before MIDI patterns are emitted. The engine does
not realize one role successfully and discover the missing gong at the end.

The executable checks four assignments and four correspondence branches.
This evidence is package-independent: downstream inspection can see the
abstract-to-concrete split without understanding kotekan vocabulary.

`ensemble_capabilities(4)` is part of the authored plan. Reducing it to three
causes global realization to fail before any role pattern or punctuation
event is materialized.

## Understand the event count

Across the twelve cycles:

- the two roles contribute 144 attacks;
- the two boundary roles contribute 24 attacks;
- the package-level combined pattern therefore has 168 events.

The audio target later duplicates each interlocking role into lower and upper
tuning partners and adds a slower 48-event core. Those are explicit target
orchestration decisions made **after** the globally selected structural
result.

## Why duplicate only at the target

Vitale describes each kotekan strand doubled through paired gangsa and octave
registers. The current package's complementarity invariant gives every base
phase exactly one structural owner, so duplicated attacks would violate that
carrier if smuggled in as additional owners.

The tutorial retains the abstraction and adds sounding partners in the target:

```text
structural polos   → lower-paired voice + upper-paired voice
structural sangsih → lower-paired voice + upper-paired voice
```

That mapping should eventually become a typed target correspondence of its
own. It is kept visible here rather than weakening the phase-ownership
invariant.

[Previous: shape hierarchy](./02-hierarchy-and-density.md) ·
[Next: render and listen](./04-render-and-listen.md)
