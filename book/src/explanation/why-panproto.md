# Why panproto?

The neume workspace pins
[Panproto](https://github.com/aaronstevenwhite/panproto) v0.65.0 from one
upstream source across all current direct consumers. Version 0.65.0 is the
latest upstream tag as of 2026-07-25. During the prerelease architecture
migration, semantic bridges are moving into `neume-panproto`; the target is
for semantic crates to expose native Rust values and consume Panproto only
through that boundary. This chapter explains why the structural projection
still matters.

## In plain terms

Every musical object in neume (an event, a pattern, a voice, a section, a composition, a genre, a lens, an effect chain, the recipe registry, the device profile registry, the playback history) is described twice:

1. As a **Rust struct or trait** for runtime use (the audio thread reads it directly; the synth and lens implementations dispatch on it).
2. As a **panproto Schema** for cross-cutting machinery (version control, automated migrations, cross-language bridging, formal model checking, olog rendering).

The two presentations cannot drift because panproto provides law-checked round-trips (Schema -> Rust value -> Schema is identity), property-test law harnesses, and a generic-data toolchain that the workspace plugs into rather than reinvents.

## What the two-presentation discipline buys

### Versioning at the schema level

When you save a `.neu` file, the denote pass emits a panproto Schema of the program; the schema is committed to a panproto-vcs repository. `neume history diff REV1 REV2` shows the *structural* difference between two revisions: which voices were added or removed, which buses were renamed, which lens chains changed. Compare with a text-diff which only knows lines.

Three-way merge becomes a Schema merge: when two collaborators edit different voices, the merge resolves automatically because the panproto-mig framework operates on the Schema, not on the text.

Implementation: [`crates/neume-history/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-history) is a thin facade over `panproto-vcs`. The workspace adds no version-control logic; it ports the panproto repository onto musical Schemas.

### Cross-language bridges as lenses

A `panproto-lens::Lens<A, B>` is a pair of functions (`get: A -> B`, `put: A -> B -> A`) satisfying the GetPut, PutGet, PutPut laws of @foster2007combinators. The bridge between neume and Lilypond is exactly such a lens: `get` projects the neume schema into the Lilypond schema; `put` folds a Lilypond edit back into the neume schema. The laws guarantee:

- **GetPut**: `put(s, get(s)) = s`. Re-emitting the foreign source from the projection of a neume program does not change the neume program.
- **PutGet**: `get(put(s, v)) = v`. Projecting back after a foreign edit recovers the edit.
- **PutPut**: `put(put(s, v1), v2) = put(s, v2)`. Two foreign edits compose like one.

The neume-foreign crate's tests in [`crates/neume-foreign/src/views/laws.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/src/views/laws.rs) verify every bridge against the laws as a property test. Without the lens framework this would be hand-rolled and brittle; with it, the law violations become test failures rather than silent data loss.

### Generic-data tooling without rewriting

panproto ships eighteen sub-crates that together cover parsing (`panproto-parse`), schema definition (`panproto-schema`), generalised algebraic theories (`panproto-gat`), categorical models with `check_model`-verified axioms, version control (`panproto-vcs`), migrations (`panproto-mig`), lenses (`panproto-lens`), expression evaluation (`panproto-expr`), and a Nickel-based theory / lens DSL (`panproto-theory-dsl`, `panproto-lens-dsl`).

The alternative would be to hand-roll every one of these for music. Doing so would burn months of engineering on plumbing rather than on the actual musical surface. The trade-off neume makes is that the panproto stack is a hard dependency: when panproto has bugs, neume has bugs.

### Algebraic theories certified at registration

Each `theory pitch : dorian` declaration registers a `panproto_gat::Model` of the `theory_pitch` Theory. The Theory's axioms (the equations that must hold) are checked by `panproto_gat::check_model` at registration. Concretely: if a user registers a Dorian model that fails the mode-axis axioms (e.g. the model claims a 7-pitch scale with a wrong third), the check fires.

For the bundled mathematical instances in [`crates/neume-cat/src/instances/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-cat/src/instances) (`Z12`, `Zn`, `NShruti<22>`, the temporal-media operad, ...), the property-test harness in [`crates/neume-cat/src/laws.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-cat/src/laws.rs) runs `check_model` on proptest-generated carriers.

### Olog projection

A `panproto-schema::Schema` is a finite category of typed concepts (vertices) and typed relations (edges). The Spivak olog [@spivak2012olog] is the same shape with a particular interpretation as a *knowledge graph*. The neume-olog crate's `Olog::from_schema(schema) -> Olog` is the structural reading of any panproto Schema as an olog.

Result: the program's olog answers queries like "which voices route through the `room` send?" with a graph traversal rather than a text grep. The TUI's plugin-pane uses this; the `neume olog dot` CLI command renders the olog for inclusion in a sketch notebook.

## What the dependency costs

### Build time

panproto compiles eighteen crates plus several large tree-sitter grammars (under the `group-music` feature gate). First-time builds take five to ten minutes; incremental builds are sub-second.

### Version coupling

panproto's API surface evolves. The neume workspace pins one panproto release across all consumers; bumping the pin is a coordinated change. This is the trade-off for the deep dependency.

### Learning curve

Contributors must learn enough of panproto's conventions (Theory / Model / Schema / Lens / Migration / Protocol) to navigate the codebase. The reference chapters and the [Explanation: semantics](./semantics/index.md) sequence are written to be self-contained for this purpose.

## The alternative

Without panproto, neume would either:

- **Hand-roll versioning**: a custom diff / merge / blame system over the AST. Likely text-diff-based, losing structural awareness. The microhouse_d_dorian example's source is 382 lines; without structural diff, a rename of a single bus would surface as dozens of touched lines.
- **Hand-roll lens laws**: each foreign-language bridge as bespoke code with bespoke tests. Without a generic lens framework, the laws are stated in documentation but not checked; round-trip violations would surface as data loss in production.
- **Lose model checking**: each registered theory model would be unchecked at registration. A Dorian recipe with a buggy third would only fail when a piece written against it sounded wrong.

Each of those would be solvable, but the engineering would be substantial and recurring. panproto absorbs them all behind one dependency.

## Citations

The lens-law framework is @foster2007combinators. The olog framework is @spivak2012olog. Generalised algebraic theories are @cartmell1986generalised; categories with families (the semantic structure panproto-gat implements) are @dybjer1996internal. The collection of all of these into a single toolchain is panproto's contribution.

## See also

- [Explanation: architecture](./architecture.md)
- [Explanation: foreign bridges as lenses](./foreign-bridges.md)
- [Explanation: composition history and merge](./composition-history.md)
- [Explanation: recipe fibration](./recipe-fibration.md)
- [Explanation: semantics overview](./semantics/index.md)
- [panproto repository](https://github.com/aaronstevenwhite/panproto)
