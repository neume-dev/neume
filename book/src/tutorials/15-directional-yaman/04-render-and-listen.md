# Render and hear the complete route

Time budget: about twenty-five minutes.

The final source binds the checked route to a fixed MIDI target and assigns
the result to a voice.

```neume
{{#include ../../../../examples/book/directional-yaman/pedagogical-opening.neu:modal_target}}
```

The target parameters are deliberately explicit:

- `base_midi=60` maps degree zero in register zero to middle C for this
  listening study;
- `step_ticks=360` gives each position three quarters of one beat;
- `velocity=82` keeps articulation even so movement is easier to follow;
- `gesture_policy=:discrete_positions` states that this fixed target will
  retain authored gesture evidence but sound the authored positions as
  discrete MIDI notes.

The framework still identifies its 22-step coordinate carrier. The MIDI
target uses a named nearest-semitone approximation. This is target evidence,
not a claim about Hindustani intonation.

## Play the example

From the workspace root:

```text
cargo run --release -p neume-cli -- play examples/book/directional-yaman/pedagogical-opening.neu --audio-profile /path/to/studio.toml
```

The `basic_neum` synth keeps the line direct and relatively uncolored. To
write a listening artifact:

```text
cargo run --release -p neume-cli -- play \
  examples/book/directional-yaman/pedagogical-opening.neu \
  --output /tmp/directional-yaman-opening.wav
```

Run the executable source contract:

```text
cargo test -p neume-book-tests --test directional_modal_dsl_tutorial
```

The test parses, elaborates, denotes, unparses, reparses, realizes, schedules,
and inspects the same source shown in this tutorial. It verifies all sixteen
events and checks that provenance retains:

- framework and tuning identity;
- approach label;
- ascending and descending direction;
- register band;
- cadence label;
- explicit gesture approximation policy;
- correspondence and derivation identity.

To write a standard MIDI file:

```text
cargo test -p neume-book-tests --test directional_modal_dsl_tutorial \
  write_directional_modal_tutorial_midi -- --ignored --nocapture
```

Play or import:

```text
target/book/directional-yaman-opening.mid
```

## Listen by movement, not pitch inventory

### Opening: establish Sa

The first position establishes Sa. No chord progression is implied. Keep that
reference in memory as the route leaves it.

### Approach: low Ni to Re to Ga

The first characteristic route crosses from the lower register. The package
retains the label `approach.Ga.through.Re`, the named `n.R.G` gesture, and each
signed register position.

### Dwell: Ga to tivra Ma to Ga

The line departs from Ga and returns. Motion serves the pole rather than
presenting a collection in scale order.

### Expansion: tivra Ma to Pa to Ni

The declared ascent opens the range while remaining inside the named
`madhya.to.tara` register band.

### Return: Pa to Ga to Re

The declared descent restores the lower focus. Inspection retains
`direction=descending` on every concrete event derived from this movement.

### Cadence: low Ni to Re to Sa

The closing contour rises across the register boundary and then returns to Sa.
The framework checks both arrival on the pole and the required local suffix.

## Why unsupported gestures must not disappear

The same route can be targeted with
`gesture_policy=:reject_continuous`. That plan fails because the route carries
gesture and cadence intent that plain fixed MIDI cannot express continuously.
The composer must select `:discrete_positions` to accept the approximation.

This makes target loss visible. A future continuous-pitch target can reuse the
same route and the existing ornament registry without changing the framework
or flattening the route.

## Compare against informed performances

After the synthetic study, listen to at least two musicians from Darbar's
[linked Yaman performances](https://darbar.org/raga/yaman/), preferably on
different instruments or in vocal and instrumental practice.

Do not ask only whether the same notes are present. Listen for:

- how a musician approaches and leaves Ga and Ni;
- where Sa and Pa are omitted or sustained;
- how register is unfolded;
- whether a pitch is touched, dwelt on, or ornamented;
- how phrase endings create continuity;
- how intonation and connection vary by context.

The gap between those performances and this artifact is part of the tutorial.
It identifies future modeling work more honestly than labeling a synthesized
scale authentic.

## Use the lower-level renderer when studying target design

The workspace retains a separate Rust listening renderer. It demonstrates
custom 22-step oscillator tuning, continuous glide curves, phrase-specific
durations, and a reference texture:

```rust,ignore
{{#include ../../../../crates/neume-book-tests/tests/directional_modal_tutorial.rs:yaman_render}}
```

Run it with:

```text
cargo test -p neume-book-tests --test directional_modal_tutorial
```

That renderer is an advanced target-design example. The `.neu` source is the
composer-facing route through the installed package and generic application
boundary.

## Verification boundary

The tests prove framework invariants, direction and cadence validation,
register-preserving round trip, shared structural projection, explicit target
selection, retained provenance, schedule coverage, and valid output.

They do not prove raga identity, stylistic quality, culturally situated
meaning, idiomatic intonation, correct ornament, or performance competence.
Those require listening, study, and accountable engagement with practitioners.

[Previous: project and diagnose](./03-structure-and-diagnostics.md) ·
[Tutorial overview](./index.md)
