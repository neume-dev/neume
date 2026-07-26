# Shape a density arc with complete cycles

Time budget: about twenty minutes.

Compose form with cycle sections rather than copying event arrays twelve
times.

```neume
{{#include ../../../../examples/book/cyclic-interlocking/cycle-flower.neu:cyclic_hierarchy}}
```

The result is a free hierarchy:

```text
bronze-flower
├── emergence:       3 cycles at 1/2
├── full-interlock:  6 cycles at 1
└── release:         3 cycles at 1/2
```

`cycle_hierarchy` delegates to `CycleHierarchy::sections`, which constructs an
operation template with one hole per section and closes it by substitution.
Ordered leaves retain musical order; folding the hierarchy proves the total
is twelve complete cycles. Library authors can nest these values further with
`CycleHierarchy::branch` without changing the package codec.

## Hear density without changing cycle duration

Both exact densities use `LevelMode::FixedCycle`.

At density `1/2`, each role's local event positions are spread across the
unchanged 1,920-tick cycle, so half the maximum-grid attacks survive. At
density `1/1`, all sixteen complementary attacks sound.

The cycle remains 2.5 seconds:

| Region | Cycles | Duration | Combined attack grid |
|---|---:|---:|---:|
| emergence | 3 | 7.5 s | 8 per cycle |
| full interlock | 6 | 15 s | 16 per cycle |
| release | 3 | 7.5 s | 8 per cycle |

This is an authored electronic density arc. It must not be labeled with a
named Balinese tempo or form merely because activity changes.

## Preserve the point at every density

The rational action is cycle-anchored. Phase zero remains phase zero at both
levels. Boundary punctuation is realized independently and therefore does not
disappear when role density thins.

That property makes the form audible:

```text
same boundary interval + more attacks = denser center
```

It avoids the half-time ambiguity that occurs when a score doubles durations
while also relabeling the beat.

## Validate complementarity at every declared level

The plan builder does not assume that roles disjoint at full density remain
disjoint after an arbitrary rational transform. For every distinct density in
the hierarchy it:

1. derives each role from the source cycle;
2. applies the exact fixed-cycle action;
3. records the owner of each realized start tick;
4. rejects the plan if another role claims the same tick.

The diagnostic includes density name, tick, and both role names. Nothing is
silently quantized or deleted.

Sparse levels may leave silence. That is different from collision: an
unclaimed target tick can be an intentional result of density reduction, while
two simultaneous owners violate this plan's explicit complementarity rule.

## Keep the claim narrower than irama

The package's exact density action is inspired by the general importance of
differentiated density in cyclic ensemble music. It does not infer Javanese
*irama*, Balinese tempo leadership, idiomatic elaboration, or instrument
register.

This tutorial therefore uses plain names, `half-density`, `full-interlock`, and
describes exactly what the software does.

## Develop the form structurally

Try changing one value:

- use `2 + 8 + 2` cycles for a shorter frame;
- create two distinct full-density center sections under one branch;
- change the opening density to another rational level and let construction
  test collision;
- rotate the pointed cycle while keeping the same hierarchy;
- add a second boundary level without changing role density.

Avoid rewriting 192 rendered events by hand. The hierarchy and density action
exist so the composition remains editable at the level you can hear.

[Previous: point the cycle](./01-pointed-cycle.md) ·
[Next: split and realize roles](./03-roles-and-realization.md)
