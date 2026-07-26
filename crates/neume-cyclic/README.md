# Cyclic and interlocking ensemble package

`neume-cyclic` is the theory-neutral vertical slice for pointed cycles,
hierarchical form, punctuation roles, density levels, nested ensemble roles,
global assignment, and concrete rendering. It is intentionally not a chord
library and does not put pitch-class, key, scale, tuning, or Western
voice-leading assumptions into the shared carrier.

The package wires existing abstractions rather than replacing them:

- `CycleForm` and `CycleContext` own cycle grouping and the marked phase.
- `FreeHierarchy<CycleSection>` owns formal nesting. `CycleHierarchy::sections`
  closes an explicit `HierarchyOperation` by operadic substitution.
- `EnsembleOp` and `EnsembleOperad` own nested role schemes. Leaf paths such as
  `low.first` are collision-safe identities, not ad-hoc voice strings.
- `RoleScheme` and `RoleRule::ComplementPhases` own phase derivation.
- `density_level(..., LevelMode::FixedCycle)` owns rational cycle-local
  density.
- `StrokeHit`, `StrokeBinding`, and `realize_punctuation` own boundary
  realization.
- `RealizationEngine`, `CardinalityEvent`, and `CorrespondenceRecord` own the
  global abstract-to-concrete decision and its evidence.
- `PackageContract` publishes the vocabulary, sources, and modeling limits.

## Run the complete example

From the workspace root:

```text
cargo run -p neume-cyclic --example cycle_flower
```

The example authors one eight-pulse source cycle, then describes a five-cycle
arc at two density levels. It constructs a nested two-by-two ensemble
operation and supplies four complementary leaf roles. Two punctuation roles
mark the pointed origin and the second group. The single `realize` call
selects all six roles together and returns standard structural
correspondence evidence plus concrete MIDI patterns.

The code chooses MIDI pitches and channels only at the output adapter. Those
numbers do not enter `DensityLevel`, `CycleHierarchy`, or `EnsembleOp`.

## Why density is constrained by complementarity

Roles first partition the maximum pulse grid. A section's rational density
action is then applied to every role. Some ratios preserve disjoint onsets;
others make formerly complementary parts collide. The builder checks every
declared density and rejects the latter with both role names and the exact
cycle-local tick. It does not silently quantize, delete a role, or expand a
literal event list.

This makes the contract precise:

- base role phases are disjoint and cover the full intended grid;
- every declared density preserves disjoint realized attacks;
- sparser density levels may intentionally leave silence;
- every complete cycle retains boundary punctuation at the pointed anchor.

## Research scope

The design is informed by relational principles documented in:

- Sumarsam, *Temporal and Density Flow in Javanese Gamelan* (Wesleyan
  University course notes, revised 2023);
- Wayne Vitale, “Kotekan: The Technique of Interlocking Parts in Balinese
  Music,” *Balungan* 4/2;
- Benjamin Brinner, *Knowing Music, Making Music* (University of Chicago
  Press, 1995).

Those sources motivate cyclic hierarchy, differentiated density, interacting
parts, and the refusal to equate a skeletal carrier with musical practice.
The runnable example is an original electronic abstraction, not a Javanese or
Balinese composition, transcription, or virtual instrument.

The package does not model instrument-specific technique, damping, resonance,
paired tuning, named pattern vocabularies, oral pedagogy, cueing, interpersonal
timing, repertory, or cultural meaning. A tradition package can layer those
concepts over these carriers without changing the universal kernel.

## Validation

```text
cargo test -p neume-cyclic --all-targets
cargo clippy -p neume-cyclic --all-targets --no-deps -- -D warnings
cargo doc -p neume-cyclic --no-deps
```

The tests cover bounded ensemble-operad laws, hierarchy order, exact density
reduction, role coverage, overlap, role-tree alignment, density collisions,
anchor punctuation, global correspondence cardinality, rendered density, and
capability rejection.
