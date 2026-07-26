# Changelog

## Unreleased — Phase 5 slice 2

### Added

- `schema` module with three exported builders:
  - `neume_bus_protocol()` — the open `panproto-schema::Protocol` for the bus subsystem (no per-kind edge rules; the schema builder's structural construction is the discipline).
  - `port_schema()` — `Port` + `PortKind` as a `panproto-schema::Schema`. 10 vertices (`port`, `port.{name,kind}`, `port_kind`, `port_kind.{midi,osc,cv,audio,custom}`, `port_kind.custom.tag`) + 9+ edges (`prop` for record fields, `variant` for enum cases, `type` for the kind reference).
  - `typed_bus_schema()` — `TypedBus` as a `panproto-schema::Schema` with 12 vertices (root union + 4 variant records + 7 variant fields) + 15+ edges including **4 recursive `type` edges** linking `series.left/right` and `parallel.left/right` back to the `typed_bus` union — the categorical recursion.
- 4 schema tests certifying: both builders succeed; full vertex set is present; the 4 recursive edges are present (counted exactly); the two schemas occupy disjoint namespaces (`port*` vs `typed_bus*`).

### Test totals after slice 2

- 17 unit tests + 8 integration tests = **25 total** in `neume-bus`, all passing.
- Workspace total: **1,853 tests passing, 0 failed.**

### Pending in subsequent slices

- Replace `BusTargetKind` enum (`crates/neume-dsl/src/ast.rs:50-99`) with `TypedBus` in the parsed AST. 138 references across 9 files; needs a dedicated lockstep session. Probable shape: `TypedBus<S>` generic over a Sink payload type so the DSL can attach its routing metadata (`plugin`, `preset`, etc.) at the Sink leaves without coupling `neume-bus` to DSL-specific concerns.
- Re-register the bus grammar with `panproto-grammars` for the typed-port syntax.
- Wire `neume-rt` / `neume-live` routing to consume the `TypedBus` `Op` directly via operad substitution.
- Bridge co-evolution (R3): foreign-DSL bridges with routing concepts (SuperCollider `SynthDef`, Reaper RPP track topology) update their Lenses to the new `Bus` Schema.

## Phase 5 slice 1

### Added

- New crate `neume-bus` with workspace registration.
- `port::PortKind` enum: `Midi`, `Osc`, `Cv`, `Audio`, `Custom(String)`. `compatible_with` predicate is reflexive on the well-known kinds and accepts matching `Custom` tags.
- `port::Port { name, kind }` named port type with serde round-trip.
- `bus::TypedBus` enum: `Hole { kind }`, `Sink { name, kind }`, `Series { left, right }`, `Parallel { left, right }`. Carries arity (count of holes), `output_kind`/`input_kind`, `type_check` (diagnoses `SeriesMismatch` and `ParallelMismatch`), full normalisation (right-associate series, right-associate + lex-sort parallel), and typed substitution.
- `TypedBusOperad` implements `neume_cat::ColoredOperad`: operation profiles expose every hole color and the terminal output color, identities exist per `PortKind`, and composition rejects wrong arities and colors.
- `bus::TypeError` enum with `SeriesMismatch` / `ParallelMismatch` diagnostics.

### Mathematical content

- **Normalization equations** checked by *direct enumeration* on a 7-element bus sample:
  - `series_associativity` over 343 triples (7³).
  - `parallel_associativity` over 343 triples.
  - `parallel_commutativity` over 49 pairs.
- Colored-operad profiles, identities, composition domain, profile preservation, and heterogeneous associativity checked by the shared bounded checker.
  - `compose` arity = sum of inner arities on a representative outer.
- Direct enumeration covers the separate series/parallel normalization equations without claiming a complete carrier. The shared operad report is likewise bounded to its declared MIDI/audio slices.
- **Type-checking** layered above the algebra: `Series` requires `left.output_kind() ~ right.input_kind()`; `Parallel` requires both branches to carry the same kind. Tests cover MIDI→Audio rejection and parallel-kind-mismatch rejection.

### Test totals after slice 1

- 13 unit tests + 8 integration tests = **21 total** in `neume-bus`, all passing.
- Workspace total: **1,849 tests passing, 0 failed.**

### Pending in subsequent slices

- Replace `BusTargetKind` enum (`crates/neume-dsl/src/ast.rs:50-99`) with `TypedBus` in the parsed AST. Clean break per R4; downstream call-sites updated lockstep.
- Re-register the bus grammar with `panproto-grammars` for the typed-port syntax.
- Wire `neume-rt` / `neume-live` routing to consume the `TypedBus` `Op` directly via operad substitution, replacing the string lookup tables.
- Bridge co-evolution (R3): foreign-DSL bridges with routing concepts (SuperCollider `SynthDef`, Reaper RPP track topology) update their Lenses to the new `Bus` Schema.
