# Changelog

> This is a historical implementation log. Its slice-local “pending” lists
> record what was planned at that point; they are not the current roadmap.
> The current architecture deliberately keeps `neume-output` as the concrete,
> already-materialized export boundary and uses `neume-foreign` for
> Panproto-backed structural views. See the book’s foreign-bridge explanation
> and the generalized architecture backlog for the current contract.

## Unreleased: Phase 7a slice 4

### Added

- `bridges::lilypond::lilypond_to_pattern`: Lilypond → `Pattern<MidiEvent>`.
  - `parse_lilypond_pitch` decodes diatonic letters (`c`-`b`), single accidentals (`is` sharp, `es` flat), double accidentals (`cisis`, `ceses`, `eeses`, `disis`); rejects non-pitch symbols.
  - `duration_n_to_ticks` maps Lilypond duration numerals (`1`/`2`/`4`/`8`/`16`/...) to neume ticks.
  - `lilypond_to_pattern` walks every `expression_block`, recognizes pitch-symbol runs (pitch + octave punctuation + duration integer), emits sequenced `MidiEvent`s with duration-inheritance Lilypond-style.
  - Real-input tests: scale `{ c'4 d'4 e'4 f'4 }` → MIDI 72/74/76/77; mixed durations `{ c'2 d'4 e'8 }` advance cursor; `{ cis'4 bes'4 }` → 73/82; `{ c,4 }` → 48; inherited durations across sequential notes.
- `bridges::abc::abc_to_pattern`: ABC → `Pattern<MidiEvent>`.
  - `note_letter_to_pitch` follows ABC convention: uppercase → C3 octave (C=48, B=59), lowercase → C4 octave (c=60, b=71).
  - Walks every `note` vertex globally (descendants of `note_construct`/`beam`), reads `note_letter` child for pitch.
  - Real-input tests: `X:1 T:T M:4/4 K:C CDEF GABc|` → 8 notes pitched 48/50/52/53/55/57/59/60; mixed case `ABc|` → 57/59/60.
- `bridges::supercollider::supercollider_to_synthdefs`: SC → `Vec<SynthDef>`.
  - Walks every `function_call` vertex whose `class` child is literally `"SynthDef"`, extracts the first symbol-typed argument as the SynthDef name.
  - Honest scope: SC source defines instruments, not note sequences; the bridge returns registered SynthDef names (canonical referents for downstream bus routing / MIDI program selection).
- `bridges::csound::csound_to_instruments`: Csound → `Vec<CsoundInstr>`.
  - Walks every `instrument_definition` vertex (CSD format), reads its `name`-edge child for the instrument number.
  - Honest scope: Csound `.csd` source defines instruments via `instr N ... endin` blocks; the bridge returns the registered instrument numbers in source order.
  - Real-input tests: single-instr CSD → number 1; two-instr CSD → 1, 2 in source order; empty `<CsInstruments>` → 0 instruments.

### Test totals after slice 4

- 44 unit tests + 10 integration tests = **54 total** in `neume-foreign`, all passing.
- Workspace total: **1,923 tests passing, 0 failed.**

### R2 status

- All five bridges use *only* `parse_with_protocol` for foreign-language byte flow and panproto-schema's structural API (vertex/edge `kind` strings, named-edge dispatch, AST-recorded `start-byte`/`literal-value` constraints) for traversal. Zero `format!` / `String::push_str` / `write!` for emission. The custom clippy lint enforcing R2 statically lands in a future slice.

### Pending in subsequent slices

- Reverse-direction emission via `panproto_parse::emit_with_protocol` for each bridge (slice 5). Once these achieve emission parity, the legacy string-based `neume-output/{lilypond,musicxml,rpp}.rs` writers (847 LOC) and their `neume-cli/src/export.rs` consumers get **fully deleted** (R4 clean break, pre-release).
- Custom workspace clippy lint enforcing R2 inside `crates/neume-foreign/src/bridges/`.

## Phase 7a slice 3

### Added

- `target_schemas` module: hand-authored `panproto-schema::Schema`s for `MidiEvent`, `Pattern`, `Voice`, and `Section`, which are the targets every foreign-DSL bridge translates *into*. Each schema validates structurally (vertex+edge counts pinned by test, recursive `type` edges counted exactly).
- `bridges::tidal_mini::tidal_mini_to_pattern`: full Tidal mini-notation → `Pattern<MidiEvent>` bridge.
  - Handles the entire `tidal_mini` grammar that ships in panproto v0.47.3 (22 spec constructs: rests, repetition, division, replication, elongation, probability, sample selection, ratio, random choice, group, alternation, polymetric, euclidean, superposition, dot, nested subdivision).
  - `sample_name_to_drum_pitch` covers the canonical GM drum kit (`bd/kick`, `sn/snare`, `cp/clap`, `lt/mt/ht`, `ch/hh/oh`, `cr/crash`, `rd/ride`, `cb/cowbell`).
  - `resolve_sample_fields` handles the `name:offset` syntax for *both* drums (offset = kit-variant index, pitch unchanged, channel 9) and melodic samples (offset = MIDI pitch delta from middle C, channel 0).
- `bridges::tidal::tidal_to_patterns`: **full Tidal Cycles** → `Vec<Pattern<MidiEvent>>` bridge.
  - Parses Haskell-host Tidal source through `lang-haskell`.
  - Walks the parsed Schema's vertex/edge graph *purely structurally* to find every `s/n/note/sound` call site.
  - For each, locates the nearest string-literal child vertex via byte-span comparison (no string parsing) and slices the source bytes by the AST-recorded `start-byte`/`end-byte` constraints.
  - Dispatches each extracted byte slice through the grammar-driven `parse_with_protocol("tidal_mini", ...)`.
  - Correctly handles operator chains (`d1 $ jux rev $ s "..."`), multiple patterns per script (`d1 $ ... \n d2 $ ...`), and combined function calls (`n "..." # s "..."`).
- `ForeignLanguage::Tidal` variant (distinct from `TidalMini`); `protocol_name()` returns `"haskell"` reflecting that the host language IS Haskell.

### R2 enforcement

Every byte flow between languages goes through `parse_with_protocol` (grammar-driven). The only "byte slicing" in the full-Tidal bridge uses tree-sitter-recorded `start-byte`/`end-byte` constraints. It reads the parser's structural output instead of parsing strings itself. Zero `format!`/`String::push_str`/`write!` calls occur anywhere in the bridge code.

### Test totals after slice 3

- 21 unit tests + 10 integration tests = **31 total** in `neume-foreign`, all passing.
- Workspace total: **1,900 tests passing, 0 failed.**

### Pending in subsequent slices

- Per-language bridges for Lilypond, ABC, SuperCollider, Csound following the same template as `tidal_mini`/`tidal`. Each walks the parsed Schema and emits a `Pattern<MidiEvent>`.
- Reverse direction (neume → foreign) via `panproto_parse::emit_with_protocol`. Once these achieve emission parity, the legacy string-based `neume-output/{lilypond,musicxml,rpp}.rs` writers (847 LOC) and their `neume-cli/src/export.rs` consumers get **fully deleted** (R4 clean break, pre-release).
- Custom workspace clippy lint under `lints/` enforcing R2 by rejecting `format!`/`String::push_str`/`write!` inside `crates/neume-foreign/src/bridges/`.

## Phase 7a slice 2

### Added

- Concrete music-DSL parsing via the upstream panproto GitHub repo at tag `v0.47.3` (the crates.io distribution of `panproto-grammars` is stub-only; the git tag bundles the actual tree-sitter grammar binaries).
- All `panproto-*` dependencies for `neume-foreign` pulled from the same git tag so `Schema` type identity holds across crate boundaries.
- 6 new integration tests exercising **real source for every bundled music DSL**:
  - `lilypond_parses_into_a_non_trivial_schema`: `\version "2.24.0"\n\score { ... }`
  - `abc_parses_a_simple_tune`: full ABC header + tune body
  - `supercollider_parses_a_simple_synthdef`: `SynthDef(\test, ...).add;`
  - `csound_parses_a_simple_orc_file`: `instr 1 ... endin`
  - `tidal_mini_parses_a_simple_pattern`: `bd ~ bd ~`
  - `distinct_grammars_produce_distinct_summaries_on_distinct_input`: sanity that the protocol dispatch is actually routing.

### Test totals after slice 2

- **10 tests** in `neume-foreign`, all passing.
- Workspace total: **1,900 tests passing, 0 failed, 12 ignored.**

### Pending in subsequent slices

- Slice 3: define neume-side AST Schemas under `crates/neume-foreign/schemas/{lilypond,abc,supercollider,csound,tidal_mini}_ast.proto` and ship `panproto-lens` bridges to/from the neume core Schemas.
- Slice 4: enforce R2 (no string emission) via a custom clippy lint under `lints/`.
- **Final**: delete the legacy string-based `neume-output/{lilypond,musicxml,rpp}.rs` writers (847 LOC) and their `neume-cli/src/export.rs` consumers once the AST bridges achieve emission parity (R4 clean break; pre-release).

## Phase 7a slice 1

### Added

- New crate `neume-foreign`: the AST-to-AST bridge architecture surface for foreign DSLs.
- `ForeignLanguage` enum: `Lilypond`, `Abc`, `SuperCollider`, `Csound`, `TidalMini` with canonical `protocol_name()` snake-case identifiers.
- `ForeignError` enum: `LanguageNotRegistered`, `Parse`.
- `ForeignRegistry` wrapping `panproto_parse::ParserRegistry` with a music-DSL-oriented `parse(language, source, path)` surface and a `has(language)` probe.
- `bridge::SchemaSummary { vertex_count, edge_count }` projection of a parsed `Schema` to its cardinality invariants.
- `bridge::parse_to_schema_and_summary` convenience returning both the full Schema and its summary.
- 5 integration tests certifying: registry constructs, every `ForeignLanguage` has a canonical snake_case `protocol_name`, `SchemaSummary` correctly counts on hand-constructed Schemas, unregistered-language parse returns a clear error (not a panic), `ForeignLanguage` round-trips through serde.

### Tree-sitter alignment

- Workspace `tree-sitter` pin moved from `^0.26` to `^0.25` to align with panproto-parse / panproto-grammars (which pin tree-sitter ^0.25 via their `links = "tree-sitter"` native dep). Compatible with neume-grammar / neume-dsl / neume-cli with one small API tweak in `walk.rs` (the `node.child_count()` → `field_name_for_child(u32)` signature shift). All 1,867 workspace tests pass after alignment.

### Discovery (crates.io stub)

- The crates.io distribution of `panproto-grammars` is intentionally a stub: its `build.rs` only populates the grammar table when consumed from the upstream panproto workspace (where `grammars.toml` and the vendored grammar sources live). From crates.io, `panproto_grammars::grammars()` returns empty.
- Slice-1 therefore ships the *architecture* (registry shape, language enum, error types, summary projection) without depending on grammar auto-loading. Slice-2 will register individual per-language grammars via `panproto_parse::ParserRegistry::register_external_grammar` using individual `tree-sitter-*` crates (`tree-sitter-lilypond`, etc.) as they become available on crates.io.

### Pending in subsequent slices

- Slice 2: register concrete grammars from individual `tree-sitter-*` crates (or upstream `panproto-grammars-music` companions), beginning with Lilypond as the most music-theoretical bridge.
- Slice 3: define neume-side Schemas for each foreign language's AST (lilypond_ast.proto, abc_ast.proto, etc.) and ship `panproto-lens` lenses to/from the neume core Schemas.
- Slice 4: enforce R2 (no string emission) via a custom workspace clippy lint under `lints/` rejecting `format!`/`write!`/`push_str` inside `crates/neume-foreign/src/bridges/`.
- **Deletion**: once the AST bridges achieve emission parity, the legacy string-based `neume-output/{lilypond,musicxml,rpp}.rs` writers and their consumers in `neume-cli/src/export.rs` get *fully deleted* (no shims per R4). Pre-release; clean break.
