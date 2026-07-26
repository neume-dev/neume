# Inspect the directional framework

Time budget: about twenty minutes.

Start by asking what the package knows before composing with it.

```neume
{{#include ../../../../examples/book/directional-yaman/pedagogical-opening.neu:modal_framework}}
```

`pedagogical_yaman()` constructs the checked framework through the installed
modal package. Its admitted equal-step degrees are:

```text
Sa  Re  Ga  Ma(tivra)  Pa  Dha  Ni
 0   4   7      11      13   17  20
```

The ascending and descending carriers happen to contain the same degrees in
this bounded Yaman model. They are nevertheless distinct values. Another
framework can admit different arrival degrees in each direction without
changing the route or transform interfaces.

## Retain the existing categorical carrier

`DirectionalFramework::directed_sub_gis()` recovers the existing
`DirectedSubGis<22>` and certifies it. This is important architectural reuse:
the high-level package did not replace categorical interval structure with a
new ad hoc scale vector.

The ambient generalized interval system is all 22 equal steps. Each directional
carrier is a subset that is:

- nonempty;
- canonicalized;
- closed at the octave boundary;
- checked against the ambient carrier.

It is a **sub-GIS check model**, not a claim that arbitrary translations keep
every member inside Yaman. A modal subset is generally not closed under all
chromatic transpositions.

## Add hierarchy without turning it into harmony

The framework declares five poles:

| Name | Step | Internal function |
|---|---:|---|
| Sa | 0 | foundation |
| Ga | 7 | primary |
| Ni | 20 | secondary |
| Pa | 13 | pivot |
| MaTivra | 11 | boundary |

These roles describe melodic emphasis and routing. They do not create roots,
chord qualities, functional harmony, or a universal theory of tonal
attraction.

The source materials justify paying attention to Ga, Ni, Pa, and Sa, but also
warn against rigidly reducing practice to a two-note vādī-samvādī theory.
Bonnie Wade's
[Hindustani rāga overview](https://music.arts.uci.edu/abauer/148_2018/readings/Hindustani%20Raga_India_Garland.pdf)
notes that performance may distribute emphasis among more than two pitches
and that practice is more flexible than the analytical theory built from it.

## Name gestures as paths

The package keeps three finite contours:

| Name | Positions in the study | Signed 22-step intervals |
|---|---|---:|
| `n.R.G` | low Ni → Re → Ga | `+6, +3` |
| `n.R.S` | low Ni → Re → Sa | `+6, -4` |
| `P.G.R` | Pa → Ga → Re | `-6, -3` |

The interval list is register-aware. Low Ni at `(20, -1)` lies two ambient
steps below middle Sa; middle Ni at `(20, 0)` lies twenty steps above it.
Reducing both to degree 20 would destroy the contour.

Darbar's [Yaman guide](https://darbar.org/raga/yaman/) lists these phrase
families while also presenting ascent and descent. The distinction matters:
`n R G` is not merely three adjacent entries selected from a scale. It is an
approach with direction and a destination.

## Make cadence stricter than “ends on a legal note”

`return.to.Sa` requires:

1. arrival on the pole named `Sa`;
2. a final interval suffix matching `n.R.S`.

The route `[Pa, Ga, Re]` contains only admitted degrees, yet it is not this
cadence. The framework reports both failure to resolve and suffix mismatch
instead of blessing it because every pitch belongs to the carrier.

The lower-level Rust contract makes these invariants directly inspectable:

```rust,ignore
{{#include ../../../../crates/neume-book-tests/tests/directional_modal_tutorial.rs:yaman_framework}}
```

## Keep the tuning claim narrow

At Sa = 146.83 Hz, this tutorial later maps step \\(d\\) and register \\(r\\)
to:

\\[
f(d,r)=146.83\cdot 2^{(22r+d)/22}.
\\]

That is exact **22-EDO target arithmetic**, not exact Hindustani intonation.
Changing the target to measured, ratio-based, or performer-authored
frequencies should not require changing poles, movement functions, or
structural projection.

[Next: shape six phrase movements](./02-route-and-gesture.md)
