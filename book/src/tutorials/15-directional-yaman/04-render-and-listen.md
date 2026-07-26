# Render and hear the complete route

Time budget: about twenty-five minutes.

The final function validates, projects, analyzes, schedules, and renders the
study.

```rust,ignore
{{#include ../../../../crates/neume-book-tests/tests/directional_modal_tutorial.rs:yaman_render}}
```

The complete renderer is compiled inside
`directional_modal_tutorial.rs`. It writes a 48 kHz stereo floating-point WAV
using:

- Sa at 146.83 Hz;
- the framework's equal 22-step coordinates;
- a three-partial, flute-like synthesized lead;
- target-specific log-frequency glides between positions;
- slow attacks and releases rather than equal percussive notes;
- longer durations on structurally emphasized Sa, Ga, and Ni;
- a separately synthesized, repeating Sa–Pa reference texture.

The reference texture is **tanpura-like**, not a physical model or sampled
tanpura. The lead is **flute-like**, not a bansuri model and not a claim about
breath or ornament technique. Those names describe restrained target timbres
chosen for listening clarity.

## Run the executable tutorial

```text
cargo test -p neume-book-tests --test directional_modal_tutorial -- --nocapture
```

The test:

1. validates the framework and categorical carrier;
2. validates all sixteen positions and six movements;
3. projects and exactly decodes the route;
4. checks hierarchical regions, ordering relations, and prescriptive status;
5. schedules one target note for every structural position;
6. renders a temporary stereo WAV;
7. reopens the artifact and verifies its format.

To keep the listening artifact:

```text
cargo test -p neume-book-tests --test directional_modal_tutorial write_directional_modal_study_artifact -- --ignored --nocapture
```

Play:

```text
target/book/directional-yaman-study.wav
```

## Listen by movement, not pitch inventory

The exact seconds vary slightly with phrase gaps. Follow this route:

### Opening: establish Sa

The reference texture appears before the lead. Sa is sustained without a
chordal progression. Listen to it becoming a point of reference, then keep
that reference in memory when the melody leaves.

### Approach: low Ni → Re → Ga

The first characteristic route crosses from the lower register. Re is brief;
Ga receives time. The glide is target-authored evidence of connection, but its
speed and curve are not encoded as universal Yaman grammar.

### Dwell: Ga → tivra Ma → Ga

The line departs from Ga and returns. This is the clearest contrast with a
scale exercise: motion serves the pole rather than presenting the collection
in order.

### Expansion: tivra Ma → Pa → Ni

The register opens while the drone remains stable. Ni is sustained as the
secondary pole. The route does not rush onward to upper Sa simply to complete
an octave.

### Return: Pa → Ga → Re

The declared descent restores the lower focus. Listen for the longer Ga inside
the return rather than hearing all three positions as equal steps.

### Cadence: low Ni → Re → Sa

The closing contour rises across the register boundary and then returns to Sa.
That local turn is why cadence cannot be validated by global descending motion
or final pitch alone.

## Compare against informed performances

After the synthetic study, listen to at least two musicians from Darbar's
[linked Yaman performances](https://darbar.org/raga/yaman/), preferably on
different instruments or in vocal and instrumental practice.

Do not ask only “are the same notes present?” Listen for:

- how a musician approaches and leaves Ga and Ni;
- where Sa and Pa are omitted or sustained;
- how register is unfolded;
- whether a pitch is touched, dwelt on, or ornamented;
- how phrase endings create continuity;
- how intonation and connection vary by context.

The gap between those performances and this artifact is part of the tutorial.
It identifies future modeling work more honestly than labeling a synthesized
scale “authentic.”

## Separate structure from target choices

The target schedule gives the sixteen route positions specific durations:

```text
3.8 | 1.5 1.7 3.8 | 3.5 1.8 4.0
    | 2.0 2.4 4.0 | 2.8 3.1 3.0 | 1.8 1.9 5.4 seconds
```

Changing those durations does not mutate the route. Neither do these target
experiments:

- replace 22-EDO frequencies with performer-authored frequencies;
- replace generic glides with typed ornament curves;
- send movement regions to an interactive performer rather than rendering;
- render the same route with a sampled instrument;
- add a free-time controller that stretches phrase regions;
- register a target that refuses unsupported ornaments instead of approximating
  them.

What should remain stable is the high-level movement structure and the
evidence for any approximation.

## Verification boundary

The tests prove framework invariants, direction and cadence validation,
register-preserving round trip, shared structural projection, schedule
coverage, and valid audio output.

They do not prove rāga identity, stylistic quality, culturally situated
meaning, idiomatic intonation, correct ornament, or performance competence.
Those require listening, study, and accountable engagement with practitioners.

[Previous: project and diagnose](./03-structure-and-diagnostics.md) ·
[Tutorial overview](./index.md)

