# Shape six phrase movements

Time budget: about twenty-five minutes.

Now construct the package's researched opening route and validate it before
choosing durations or a synthesizer.

```neume
{{#include ../../../../examples/book/directional-yaman/pedagogical-opening.neu:modal_route}}
```

`yaman_opening(framework)` returns sixteen positions grouped into six
movements:

| Movement | Function | Positions |
|---:|---|---|
| 1 | establish Sa | `S` |
| 2 | characteristic approach | `n R G` |
| 3 | dwell on Ga | `G M G` |
| 4 | declared ascent | `M P N` |
| 5 | declared descent | `P G R` |
| 6 | cadence to Sa | `n R S` |

Read the rows as one directed route:

```text
S  | n R G- | G M G- | M P N- | P G R- | n R S--
```

The dashes suggest duration only. Timing remains a target decision until the
renderer in chapter four.

## Establish before expanding

The opening `Establish { pole: "Sa" }` contains one sustained position. It does
not prove a pole merely by counting pitch occurrences across a finished note
list. The composer's intent survives as a named movement.

The next phrase approaches Ga from low Ni through Re. Register is essential:

```rust,ignore
MelodicPosition::new(20, -1); // low Ni
MelodicPosition::new(4, 0);   // middle Re
MelodicPosition::new(7, 0);   // middle Ga
```

The route therefore rises by six steps and then three. If low Ni were silently
octave-folded, the same printed degrees would appear to fall.

## Dwell by leaving and returning

`G M G` is a `Dwell` movement, not an instruction to hold a single oscillator
on Ga. It moves away and returns, ending at the named pole. In the audio target,
the two Ga events are long and the intervening tivra Ma is shorter. The
framework itself requires only the destination, leaving a later policy free to
decide duration and articulation.

This is a useful separation:

- the framework says **which position functions as a pole**;
- the route says **this movement dwells there**;
- the target says **how emphasis becomes audible**.

## Declare contour, then check actual motion

The fourth and fifth movements use `Traverse`.

`M P N` declares `Ascending`. `P G R` declares `Descending`. Diagnostics
calculate actual motion from degree plus register and compare every nonstationary
transition with the declaration.

Changing `P G R` to `P G N` would produce ascending motion at the end even
though all three degrees remain legal. The resulting
`DeclaredDirectionViolation` identifies movement and transition rather than
returning an unstructured “invalid route.”

## Close with a characteristic return

The final low-Ni-Re-Sa phrase is intentionally oblique: it rises across the
register boundary, then falls to Sa. A cadence check therefore cannot be
replaced by one global “descending” flag.

This is where named gesture and named cadence complement each other:

- `n.R.S` records the exact local contour;
- `return.to.Sa` records the structural resolution;
- the route movement records that this occurrence functions as a cadence.

## Why this is a listening study, not an ālāp

*The Raga Guide* describes ālāp as an extended, unmeasured exposition in which
a musician explores phrases and gradually unfolds registers. It also stresses
that learning rāga movement requires sustained association with teachers and
repertoire.

Our six-movement route is fixed, short, and exhaustively validated against a
small schema. Call it a **directional listening study**. Do not infer that
passing `framework.diagnose()` makes it an ālāp, an idiomatic improvisation, or
a complete account of Yaman.

## Experiment without reducing the route to a scale

Before moving on, try one structural change:

- repeat `G M G` inside the dwell movement;
- add a second approach to Ni in the upper register;
- lengthen a movement at the target layer without changing its positions;
- deliberately reverse a traverse and inspect the diagnostic;
- create a cadence containing legal pitches but the wrong suffix.

Avoid sorting all positions by pitch. Sorting would erase exactly what this
package adds: movement function, direction, register, approach, and return.

If you are extending the package itself, the lower-level route check shows the
same value before it crosses the package codec:

```rust,ignore
{{#include ../../../../crates/neume-book-tests/tests/directional_modal_tutorial.rs:yaman_route}}
```

[Previous: inspect the framework](./01-framework-not-scale.md) ·
[Next: project and diagnose](./03-structure-and-diagnostics.md)
