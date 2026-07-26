# Project and diagnose without flattening

Time budget: about twenty minutes.

The route is package-owned data. To compose it with the rest of Neume, project
it into the shared structural system.

```rust,ignore
{{#include ../../../../crates/neume-book-tests/tests/directional_modal_tutorial.rs:yaman_structure}}
```

The projection creates:

- one entity per movement;
- one `precedes` relation between each adjacent pair;
- one region for the complete route;
- one hierarchical child region per movement;
- payload fields retaining function, reference, direction, register band, and
  every register-aware position.

`decode_route` then reconstructs the package value exactly. The executable
assertion checks that projection has not erased or invented structure.

Application code does not have to repeat this plumbing. The source selects a
target through the package transform and then invokes the package realizer:

```neume
{{#include ../../../../examples/book/directional-yaman/pedagogical-opening.neu:modal_target}}
```

The generic application boundary creates the realization request,
correspondence, derivation trace, output provenance, and scheduled events.
Inspection can still recover the route identity and every retained movement
field from the concrete result.

## See why movement entities matter

Suppose a later transform asks to “extend the dwell without changing the
cadence.” On a flat `Vec<Note>`, it must rediscover where the dwell begins and
ends. The projected diagram already has stable movement entities and child
regions. A transform can focus the `dwell.Ga` region while preserving the
route-level order and cadence entity.

The diagram also avoids universalizing Yaman:

- entity kind: `neume.modal.entity.route_movement`;
- package: `org.neume.theory.directional_modal`;
- analysis frame: `neume.modal.directional_route`;
- payload: open, typed extension data.

The shared core knows how to carry entities, relations, regions, and
provenance. The modal package owns the meaning of the fields.

## Treat diagnostics as evidence

`analyze_route` runs framework diagnostics and stores their codes and movement
indices in the analysis payload. The returned bundle also retains full typed
diagnostics.

A valid route has an empty diagnostic sequence. An invalid route remains
representable and inspectable. It is not silently corrected.

For example, this edit keeps legal degrees but contradicts its declared
direction:

```rust,ignore
RouteMovement::new(
    "claimed.ascent",
    MovementKind::Traverse {
        direction: MelodicDirection::Ascending,
    },
    vec![
        MelodicPosition::new(20, 0),
        MelodicPosition::new(13, 0),
    ],
)?;
```

The package reports `modal.direction.contour` at the exact transition. A
candidate selector can reject it, a teaching tool can display it, or an
interactive editor can guide revision. None needs to parse an English error.

## Distinguish three validation questions

For each transition, the package can ask:

1. Is the arrival degree admitted by the carrier for the **actual** direction?
2. Does actual register-aware motion agree with the movement's **declared**
   direction?
3. Does the complete movement fulfill its named pole, gesture, register, or
   cadence function?

These are different failures. Keeping them separate supports frameworks with
asymmetric ascent and descent, while also catching a route that mislabels a
legal descending phrase as ascending.

## Keep prescriptive analysis honest

The generated analysis is `Prescriptive` because it checks authored intent
before realization. It is not a transcription of what a performer played and
not a machine-learned rāga classifier.

Its provenance names both:

- the finite Yaman tutorial source;
- the categorical directed-sub-GIS abstraction reused by the package.

Provenance does not make the cultural model complete. It makes its software
lineage inspectable.

## Do not lower merely to make rendering easy

The next chapter maps every `MelodicPosition` to an oscillator frequency, but
it consumes the validated route only after analysis. The source route remains
available alongside the audio artifact.

That order matters:

```text
framework + route → structural projection + analysis → target schedule → WAV
```

If a future performer-oriented target needs alternate intonation, richer
ornament, or interactive timing, it can replace the last two stages without
rewriting the structural route.

[Previous: shape the route](./02-route-and-gesture.md) ·
[Next: render and listen](./04-render-and-listen.md)
