# Generalized musical behavior baselines

Status: executable baseline for ARC-006
Captured: 2026-07-25
Applies to: parse, schedule, live-horizon, real-time dispatch, and offline-render
behavior

## Why this baseline exists

The generalized architecture is allowed to replace every unreleased source
spelling and Rust API in this workspace. It is not allowed to silently replace
the musical relationships those surfaces express.

This baseline therefore records invariants, not snapshots. A fixture may be
rewritten when the grammar changes. An assertion should survive that rewrite
when the composition still means the same thing. Exact syntax, AST layout,
debug output, event serialization, and sample-by-sample audio are deliberately
outside this contract.

The executable part lives in
[`crates/neume-dsl/tests/architecture_baselines.rs`](../../crates/neume-dsl/tests/architecture_baselines.rs).
It compiles each fixture, unparses it to the current canonical language,
reparses it, and requires the second schedule to equal the first. This makes
the unparser a migration aid without making any current spelling permanent.

## Executable musical baseline

| Musical family | Relationship that must survive | What the test avoids freezing |
| --- | --- | --- |
| Tonal field | Every realized pitch belongs to the chord active at that event's onset; the progression produces more than one pitch class. | A particular voicing heuristic, absolute octave, AST node, or chord-pipe spelling. |
| Non-12-TET modal motion | The named mode and tuning reach the schedule; an ascending and descending degree contour retains its direction; the period degree is an octave above and the phrase returns to its tonic. | Exact temperament lookup internals, cents rounding, or the present degree-token spelling. |
| Cyclic and interlocking music | Structural punctuation coincides at the cycle boundary and remains within the bar; complementary roles have disjoint onsets whose union covers the intended pulse grid. | Generated voice names, pattern-construction syntax, or one tradition-specific implementation type. |
| Live generation | The solver carries an explicit one-bar commit horizon, a typed cue changes a named objective, and the worker exposes the same horizon when it starts. | Thread scheduling, candidate arrival order, solver internals, or the current live-solve syntax. |

These are deliberately relational assertions. For example, the tonal test does
not say that a note must become MIDI 64. It says that the realized note must be
a member of the harmonic context at that point. The cyclic test does not bless
one hard-coded eight-note melody. It says that the two roles remain
complementary.

### Parse and canonicalization contract

For a representative program:

1. Parsing must succeed or return a sourced diagnostic; it must not hang.
2. Scheduling the parsed program must produce a valid `Schedule`.
3. Unparsing, reparsing, and rescheduling must preserve that schedule.
4. A syntax-only language redesign updates the source fixture, not the musical
   assertions.

The current tree-sitter walkers enforce a 500 ms parse deadline in
[`walk.rs`](../../crates/neume-dsl/src/walk.rs) and
[`voice_spans.rs`](../../crates/neume-dsl/src/voice_spans.rs). That deadline is a
hard responsiveness guard for a single parse request, not a claim that normal
parses should take hundreds of milliseconds.

### Scheduling contract

Scheduling is control-plane work. Parsing, constraint construction, solving,
voice expansion, event sorting, plug-in discovery, and buffer growth are
forbidden in the audio callback.

The current implementation has no wall-clock watchdog around ordinary
`neume_dsl::schedule`. ARC-006 must not disguise that absence as a measured
guarantee. The current explicit scheduling budgets are:

- A parse request has a 500 ms hard deadline.
- Ordinary schedule construction has no real-time deadline and must remain off
  the callback thread.
- An anytime-solver worker is expected to produce progress within the existing
  two-second test deadline. This is a worker-liveness budget, not an audio
  deadline.
- A live commit horizon must be at least the maximum temporal extent of an
  emitted event. A note may not be committed when its note-off would lie beyond
  the safe horizon. The executable representative uses one bar.
- Runtime delivery is capacity-bounded: the scheduler reserves 16,384 events
  and the engine reserves 32,768 entries in caller-owned dispatch scratch.
  Overload must be reported or counted; callback code must not grow the
  containers to accommodate it.
- A streaming source performs at most 65,536 generation steps in one advance,
  preventing an unbounded callback-side loop.

The dedicated release-mode performance suite now samples schedule construction
after five warm-ups, collects 31 measurements, and gates the 95th percentile
for a 24-voice, 32-bar fixture. This is a regression class, not an audio-thread
deadline. Schedule construction remains control-plane work.

### Generalized realization performance fixtures

TEST-006 uses deterministic work budgets in ordinary CI; it does not confuse
shared-runner wall time with a real-time guarantee. The representative exact
realization fixture has two positions, two candidates per position, and four
explicit transitions. It must generate four candidates, evaluate four
transitions, and reproduce the brute-force optimum. The live fixture has three
positions and a two-position future horizon. One prefix commit must slide the
window, one future edit must cause one bounded rebuild, committed result IDs
must remain unchanged, and a second commit must slide to the final one-position
window. An observation beyond that published extent is clamped.

The materialization fixture produces one generic event and one continuous
control signal with two points. Exactly one provenance row per output is
required. Repeating exact search, finalization, and materialization must retain
the same result, derivation, trace, and plan IDs.

Package/theory resolution benchmarks use registry entry counts rather than
elapsed milliseconds: resolution is an off-thread ordered-map lookup, and
duplicate or missing entries must fail without fallback discovery. Candidate
limits are supplied by each registered generator; the fixture limit is eight
and the engine rejects a layer that exceeds its declared bound.

## Stable performance classes

[`performance_regression.rs`](../../crates/neume-cli/tests/performance_regression.rs)
uses five warm-ups and 31 sorted samples for every class. CI checks the 95th
percentile against explicit, intentionally conservative limits:

| Class | Representative workload | P95 limit |
| --- | --- | ---: |
| Schedule | 24 voices over a 32-bar form | 50 ms |
| Package resolution | 128 exact immutable lookups | 2 ms |
| Realization | Five-cycle cyclic ensemble through the generic realization engine | 50 ms |
| Incremental edit | One topology-stable Tidal event-token edit | 2 ms |
| Audio callback | 256 frames with 12 active built-in synth voices | 5.333 ms physical period |
| Render throughput | Quarter-second looping audio render | 125 ms, or at least 2x real time |

Timing results are not used to prove allocation safety.
[`performance_invariants.rs`](../../crates/neume-cli/tests/performance_invariants.rs)
separately verifies zero allocation for exact package lookup, a warmed synth
block, and a sustained 4,096-block mixed scheduler and synth workload. It also
checks retained dispatch capacity and bounded overload accounting. Runtime
telemetry has a separate 4,096-publication mixed callback test that injects
recoverable underruns and requires monotonic dropout counts, bounded finite CPU
load, and a live stream status.

Run the complete timing gate locally with:

```sh
cargo test --release -p neume-cli \
  --test performance_regression -- --ignored --nocapture
```

The `performance` workflow runs that gate, the deterministic invariant suite,
the retained foreign-edit benchmark, and sustained audio telemetry on pull
requests and a weekly schedule.

## Audio-callback budget

The physical completion deadline for a callback is:

```text
deadline_seconds = block_frames / sample_rate_hz
```

At the workspace's common 48 kHz rate, a 512-frame block has 10.667 ms and a
256-frame block has 5.333 ms. The callback must return within the actual device
period. This deadline is normative even though ordinary CI cannot reliably
prove wall-clock real-time behavior.

The enforceable callback budget is:

- zero heap allocations and zero reallocations after warm-up;
- zero blocking I/O;
- zero mutex acquisition or other potentially blocking synchronization;
- only bounded loops and bounded queues;
- caller-owned, preallocated dispatch and audio scratch;
- no parser, general scheduler, constraint solver, plug-in discovery, or
  instance activation.

[`rt04_no_alloc.rs`](../../crates/neume-synth/tests/rt04_no_alloc.rs) provides the
counting-allocator proof for steady-state synthesis and engine-kind changes at
48 kHz with 256 frames. It tests allocation behavior, not elapsed time.
[`scheduler.rs`](../../crates/neume-engine/src/scheduler.rs) and
[`engine.rs`](../../crates/neume-rt/src/engine.rs) provide allocation-free
dispatch into retained caller storage.

The bounded capacities visible at the real-time boundary are:

| Surface | Capacity |
| --- | ---: |
| Runtime scheduler store | 16,384 events |
| Engine dispatch scratch | 32,768 entries |
| Synth event ring | 256 events |
| VST3 events per block | 256 |
| VST3 parameter queues | 256 |
| VST3 points per parameter queue | 64 |
| Stream-generation steps per advance | 65,536 |

These are overload boundaries, not composition-size recommendations. If a
design changes one, its tests and overload policy must change together. Silent
allocation, blocking, or an unbounded retry loop is not an acceptable way to
raise a boundary.

## Offline render observations

The tutorial finales were rendered for eight seconds through the current CLI at
the time of capture. This is evidence that the generalized notation reaches the
renderer and its built-in hosts; it is not a golden-audio checksum.

| Tutorial finale | Peak | RMS | Automation events | Built-in hosts observed |
| --- | ---: | ---: | ---: | --- |
| Hindustani Yaman in teental | 0.4804 | 0.0435 | 8 | `soft_lead`, `default`, `ambient_drone`, `reverb` |
| Javanese cycle and tempo study | 0.4476 | 0.0340 | 10 | `default`, `fm_bell`, `harmonic_bell`, `soft_lead`, `fm_marimba`, `reverb` |
| Balinese core and interlock | 0.2041 | 0.0238 | 11 | `fm_marimba`, `evolving_bell`, `harmonic_bell`, `micro_pluck`, `fm_bell`, `reverb` |
| Son onset map | 0.5193 | 0.0392 | 10 | `deep_bass`, `default`, `fm_marimba`, `micro_pluck`, `soft_lead` |
| Ottoman meter study | 0.7610 | 0.0405 | 11 | `default`, `hollow_flute`, `fm_bass`, `micro_pluck`, `ambient_drone` |
| Maqam Rast complete study | 0.5077 | 0.0500 | 12 | `hollow_flute`, `default`, `micro_pluck`, `ambient_drone`, `reverb` |

The durable render assertions are:

- the CLI exits successfully and emits no plug-in diagnostic;
- output samples and reported statistics are finite;
- peak and RMS are nonzero;
- the render does not clip (`peak <= 1.0`);
- intended instrument/effect hosts are discoverable;
- a score containing automation delivers nonzero automation events.

The exact peaks and RMS values above are observations only. Preset refinement,
mixing changes, envelopes, dynamics, sample-rate conversion, and a different
render duration may legitimately change them.

The files used for the observation were:

- [`examples/book/hindustani/04-yaman-in-teental.neu`](../../examples/book/hindustani/04-yaman-in-teental.neu)
- [`examples/book/javanese/03-cycle-and-tempo-study.neu`](../../examples/book/javanese/03-cycle-and-tempo-study.neu)
- [`examples/book/balinese/03-core-and-interlock.neu`](../../examples/book/balinese/03-core-and-interlock.neu)
- [`examples/book/son-clave/04-onset-map.neu`](../../examples/book/son-clave/04-onset-map.neu)
- [`examples/book/ottoman-aksak/04-meter-study.neu`](../../examples/book/ottoman-aksak/04-meter-study.neu)
- [`examples/book/maqam-rast/04-complete-study.neu`](../../examples/book/maqam-rast/04-complete-study.neu)

An individual observation can be reproduced with:

```sh
cargo run -q -p neume-cli -- play \
  examples/book/maqam-rast/04-complete-study.neu \
  --output /tmp/maqam-rast.wav \
  --seconds 8
```

## Intentional breaks versus regressions

The following are intentional, acceptable clean breaks before release:

- replacing any source spelling and rewriting every in-tree example at once;
- replacing AST variants, parser implementation details, and public Rust APIs;
- replacing an unstable serialized representation with a new versioned schema;
- changing canonical whitespace or unparser formatting;
- changing exact voicings, amplitudes, presets, or solver search order when the
  documented musical relation remains true;
- deleting compatibility shims once all in-tree consumers use the replacement.

The following are regressions unless accompanied by an explicit architecture
decision that changes the musical model:

- a chord-relative voice realizes pitches outside its active chord;
- a tuning or modal context is silently discarded;
- an ascending/descending degree contour reverses or loses its period;
- interlocking roles collide or leave unintended holes;
- structural punctuation drifts away from its cycle boundary;
- a live solver commits a note whose release is outside its safe horizon;
- canonical round-tripping changes the resulting schedule;
- callback work allocates, blocks, grows without a bound, or invokes
  control-plane compilation;
- a representative render becomes silent, non-finite, clipped, or loses its
  declared automation/host path.

## Deliberately excluded contracts

ARC-006 does **not** preserve:

- legacy `.neu` spelling or obsolete grammar productions;
- AST discriminants, field order, or crate-private data structures;
- current public module paths while the workspace is unreleased;
- exact diagnostic prose, whitespace, or debug formatting;
- exact MIDI pitches where the assertion is harmonic or intervallic;
- exact event ordering for simultaneous, musically equivalent events;
- solver candidate arrival order or worker scheduling;
- the observational peak/RMS numbers;
- exact wall-clock test duration on shared CI hardware;
- the current numerical capacity values forever.

The exclusion of compatibility is not permission to remove an abstraction.
When an existing abstraction represents the relationship under test, harmonic
context, modal tuning, cyclic punctuation, complementary roles, or commit
horizon, the architecture should wire that abstraction through the new path.

## Verification

Run the executable musical baseline:

```sh
cargo test -p neume-dsl --test architecture_baselines
```

Run the focused real-time evidence:

```sh
cargo test -p neume-synth --test rt04_no_alloc
cargo test -p neume-rt --lib scheduler
cargo test -p neume-solve unsafe_note_off_horizon_is_rejected
```

For a syntax-only redesign, update the four source fixtures, run these commands,
and leave the relationship assertions unchanged. If an assertion itself must
change, record the reason as an architecture decision rather than calling the
change a parser migration.
