# neume-structure

`neume-structure` is Neume's theory-neutral structural music layer. It keeps
universal carriers independent of chord notation, MIDI, synthesis, Panproto,
and tradition-specific registries.

The crate currently provides:

- domain-separated stable IDs for theories, models, contexts, diagrams,
  entities, relations, regions, analyses, transformations, realizations,
  correspondences, and derivations;
- explicit `TheoryRef`, `ModelRef`, and `MusicalContext` values;
- validated tuning references for arbitrary EDOs, exact ratios, exact
  frequency tables, named tunings, and non-pitched models;
- meter, cycle, free-time, and bounded/open live-horizon contexts;
- ensemble capabilities with named instrument/role profiles, coordinate and
  physical-position ranges, polyphony, tuning and bend control, divisi, and
  backend-neutral output forms;
- validated instrument demands which reject unsupported ranges, units,
  tuning control, polyphony, divisi, bend, and output before rendering;
- analysis-frame and package references and deterministic seed paths;
- finite theory-indexed `MusicalDiagram` values with typed open extension
  payloads, ordered hyper-relations, validation, traversal, restriction,
  union, and substitution;
- `MusicalRegion` values over points, finite `TickRange` intervals, reusable
  `CycleForm` phases, hierarchy paths, bounded or open live horizons, and
  canonical disjoint supports;
- deterministic zero-or-more analysis overlays that reference regions without
  owning their material, with exact confidence, authority, status, provenance,
  and explicit deferred realization derivations.

Packages give entity kinds, relation kinds, and extension fields their musical
meaning. The universal crate does not reserve variants for chords, scales,
voices, or twelve-tone pitch classes. The same diagram carrier can therefore
represent a tonal sonority, an ordered or unordered pitch collection, a ratio
aggregate, a rhythmic cycle, or an unpitched ensemble role while retaining the
selected theory, model, and context.

Capability coordinates follow the same rule. The core stores a validated
dimension name, unit name, and inclusive integer range; a package decides
whether those mean frequency, a ratio-lattice exponent, a staff position, a
string and fret, a keyboard key, a stroke class, or something else. This lets
keyboard, fretted-string, vocal, divisi-string, microtonal-controller, and
non-pitched profiles share validation machinery without making any one layout
universal.

Stable identity is semantic rather than positional. Canonical content and a
versioned domain derive each digest, with the stable parent included for
derived objects. Formatting changes and unrelated collection insertion do not
rename unaffected objects. Deserialization revalidates canonical identities
instead of trusting stored digests.

Regions wire the workspace's existing tick, cycle, and hierarchy abstractions.
Their restriction and disjoint-composition operations preserve support and
diagram closure. Analyses remain separate overlays: mutually incompatible
readings may coexist, and removing a reading cannot remove an entity or
relation from the source diagram.

Panproto schemas and codecs intentionally live in `neume-panproto`.
Categorical laws live in `neume-cat`. Transform evaluation, realization, and
materialization belong to their respective higher layers. These dependency
directions are part of the prerelease clean-break architecture.

Run the crate checks with:

```sh
cargo test -p neume-structure
cargo clippy -p neume-structure --all-targets --no-deps -- -D warnings
```

See the workspace book's
[theory-indexed musical structure explanation](../../book/src/explanation/generalized-musical-structure.md)
and the
[architecture backlog](../../plans/generalized-musical-architecture-backlog.md)
for the full model and implementation sequence.
