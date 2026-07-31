# 3. Coordinate a Structural Transition

Time budget: about fifty minutes.

`Returning Light` is the final Javanese-informed miniature. It begins with a
stable low outline, middle skeleton, formal punctuation, and restrained upper
reflection. One typed transition then slows temporal flow while increasing
upper density, admits an answering melodic role, strengthens later boundary
strokes, and requires two leadership cues.

This is an original electronic teaching composition. It is not a named
gendhing, an authenticated kendhang part, or a software definition of irama.

## Research the relationship before coding it

Sumarsam's
[*Temporal and Density Flow in Javanese Gamelan*](https://sumarsam.faculty.wesleyan.edu/files/2023/01/4_Temporal_and_Density_Flow.pdf)
describes irama through relationships among temporal flow, density, melodic
elaboration, instrumental technique, mood, and ensemble interaction. His
discussion of transition emphasizes leadership by kendhang and coordinated
responses throughout the ensemble. A tempo multiplier captures almost none of
that structure.

Neume therefore removed the old `irama(level)` transform. It was a
voice-local no-op that the scheduler recognized by name and converted into a
global tempo factor. The replacement is a generic structural-transition
carrier. A package profile supplies researched, scoped relationships without
teaching the scheduler any tradition or package name.

The profile used here is deliberately modest:

| Field | Teaching value |
| --- | --- |
| profile key | `returning_light_expansion` |
| evidence identity | `central_javanese.returning_light.expansion.v1` |
| package | `org.neume.teaching.central_javanese_pathet` |
| corpus | `sumarsam_temporal_density.returning_light_teaching.v1` |
| transition span | bars 4 and 5 |
| temporal flow | `92` BPM toward `69` BPM with ease-out interpolation |
| elaboration density | `3/2`, then `2/1` |
| entering role | `melodic_direction` at bar 4 |
| punctuation | velocity emphasis after bar 5 |
| leadership | initiate at bar 4, settle at bar 6 |

The ratios and bar positions are compositional choices for this tutorial. They
are not transcriptions, universal degree rules, or equivalents of a named
irama level.

## Read and play the complete composition

Canonical file:
[`examples/book/javanese/03-cycle-and-tempo-study.neu`](https://github.com/aaronstevenwhite/neume/blob/main/examples/book/javanese/03-cycle-and-tempo-study.neu)

```neume
{{#include ../../../../examples/book/javanese/03-cycle-and-tempo-study.neu}}
```

Validate and play:

```text
cargo run -p neume-cli -- parse examples/book/javanese/03-cycle-and-tempo-study.neu
cargo run --release -p neume-cli -- play examples/book/javanese/03-cycle-and-tempo-study.neu --audio-profile /path/to/studio.toml
```

For a file render:

```text
cargo run --release -p neume-cli -- play examples/book/javanese/03-cycle-and-tempo-study.neu --output /tmp/returning-light.wav
```

Listen for this sequence:

1. Bars 1 through 3 establish the cycle without the directional answer.
2. The final leadership hit in bar 3 prepares the change.
3. Bar 4 begins the two-bar tempo ramp and the `3/2` density stage.
4. The answering role enters at the same boundary.
5. Bar 5 reaches double density.
6. The bar 6 leadership onset confirms arrival at the slower state.
7. Later punctuation is stronger, then upper activity clears before the final
   return.

## Bind logical roles instead of repeating transition parameters

Each affected voice writes the same ergonomic marker with a distinct logical
role:

```text
transition(:returning_light_expansion, :boundary)
transition(:returning_light_expansion, :elaboration)
transition(:returning_light_expansion, :melodic_direction)
transition(:returning_light_expansion, :leader)
```

The profile owns the complete transition. The source file only maps its
logical roles to composition voices. This prevents four pipelines from
drifting into four unrelated tempo, density, punctuation, and cue decisions.
Missing roles, duplicate bindings, unknown profiles, absent cue onsets, and
overlapping explicit tempo points are schedule errors.

The scheduler resolves `returning_light_expansion` through the ordinary recipe
registry. It does not compare a selected package against a hard-coded package
name. The resulting evidence retains the stable transition identity rather
than the shorter source alias.

## Inspect the reusable structure

The Rust side certifies the same transition against a complete cyclic plan:

```rust,ignore
{{#include ../../../../crates/neume-book-tests/tests/javanese_transition_tutorial.rs:coordinated_javanese_transition}}
```

This check reuses existing abstractions:

- the pointed cycle fixes the phase anchor;
- the cycle hierarchy places an opening, a `3/2` gathering section, and a
  double-density expanded section;
- complementary roles verify the ensemble-role vocabulary;
- boundary strokes verify the punctuation role;
- ensemble capabilities authorize the declared leadership signal;
- the Javanese package contract supplies sources, limits, and scope;
- scheduling evidence proves that concrete voices retained the same identity
  and provenance.

Changing the scheduler evidence's corpus, package, source keys, limit keys, or
transition identity makes the cross-check fail.

## Follow each coordinated change

The `elaboration` voice begins as a transposed reflection of
`skeletal_phrase`. At the transition it is realized at `3/2` density for one
bar and `2/1` thereafter. Those are exact rational actions inside each fixed
bar, so the cycle anchor does not move.

The independent `melodic_direction` material exists in the source from the
start, but its typed role has `EnterAtStart` disposition. The scheduler removes
its earlier events and retains the authored continuation from bar 4. Entry is
therefore evidence-backed role behavior, not a manually duplicated `strip`.

The punctuation role keeps its original stroke hierarchy. After the
transition completes, its velocities receive the profile's `6/5` emphasis.
The leader voice must contain onsets at both declared cue boundaries. Those
onsets are retained as `Initiate` and `Settle` evidence.

Finally, the shared tempo timeline gains one ease-out ramp from 92 BPM to 69
BPM. Live and offline renderers already consume that timeline, so the
transition does not create a second timing system.

## Hear the electronic orchestration honestly

The pitched presets remain role-based electronic choices:

- `harmonic_bell` supports the low decaying points;
- `fm_marimba` keeps the middle skeleton clear;
- `fm_bell` reveals the increasing upper density;
- `soft_lead` gives the entering directional strand a contrasting sustain;
- the default kit carries both formal punctuation and the separate leadership
  signal.

The leader signal uses sparse generic drum hits. It proves coordinated onset
requirements in software. It does not imitate kendhang timbre, vocabulary,
technique, interpersonal authority, or flexible timing. The shared reverb and
static panning are electronic mix decisions, not a pendhapa model.

## Understand the package boundary

The transition profile carries Sumarsam's temporal-density chapter and theory
notes as source keys. It also carries three limits:

- no equivalence to a named irama level;
- no generated or authenticated kendhang idiom;
- no claim that electronic role changes prescribe Central Javanese
  instrumental behavior.

These limits survive in scheduling evidence. They are not prose that
disappears after profile lookup.

## Completion check

The exercise succeeds when you can hear one coordinated change rather than a
tempo automation plus unrelated entrances. Mute `leadership`, then replay.
The synthesis still runs, but the source no longer satisfies the typed
transition because its coordinating cue evidence is absent.

Compare the render with the Smithsonian's
[Javanese Gamelan Music](https://asia.si.edu/explore-art-culture/audio/javanese-gamelan-music/)
recordings. The difference in tuning, decay, technique, density, collective
placement, and instrumental differentiation is the model boundary, not a
rendering defect.
