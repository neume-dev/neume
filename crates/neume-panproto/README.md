# neume-panproto

`neume-panproto` is the central protocol boundary between Neume's optimized
Rust values and the Panproto stack. Semantic crates expose ordinary validated
Rust carriers; this crate gives those carriers structural schemas, strict wire
codecs, theory/model adapters, and reusable round-trip checks.

The current bridge includes:

- a kind-tagged stable-identity schema for `SemanticId` and every typed
  structural ID;
- exact, field-level schemas and codecs for theory references, model
  requirements, model references, tunings, temporal contexts, ensemble and
  instrument capabilities, coordinate ranges, candidate instrument demands,
  analysis frames, package references, deterministic seed paths, and complete
  musical contexts;
- strict codecs for theory-indexed entities, ordered hyper-relations,
  recursive open extension payloads, and complete musical diagrams;
- strict codecs for points, intervals, cycle phases, hierarchy nodes, live
  horizons, disjoint supports, complete musical regions, and their canonical
  diagram references;
- strict codecs for exact analysis confidence, authority, status, provenance,
  zero-or-more contextual overlays, deferred realization requests, and
  explicit derivation edges;
- canonical schema validation, including adjacency indices;
- strict rejection of missing or extra fields, unknown variants, type
  confusion, noncanonical numeric forms, incompatible carrier data, and
  tampered semantic identities.

Wire values remain structural. IDs carry a closed kind tag and exact digest;
64-bit integers use two unsigned 32-bit words; floating-point frequencies use
their exact IEEE bit representation. The codecs do not store Rust JSON blobs
or reparse source-language strings.

This crate runs on parsing, registration, inspection, history, migration, and
other control-side paths. It does not belong in the audio callback. Runtime
materialization computes stable event provenance before scheduling, after
which the scheduler only copies fixed-size IDs.

All Panproto workspace dependencies are pinned from one upstream tag. The
current pin, `v0.65.0`, was verified as the latest upstream tag on 2026-07-25.

Run the crate checks with:

```sh
cargo test -p neume-panproto
cargo clippy -p neume-panproto --all-targets --no-deps -- -D warnings
```

See the workspace book's
[Why Panproto?](../../book/src/explanation/why-panproto.md) and
[theory-indexed musical structure explanation](../../book/src/explanation/generalized-musical-structure.md)
for the architectural rationale.
