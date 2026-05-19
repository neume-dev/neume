# Changelog

## Unreleased — Phase 3 slice 2

### Added

- `LensArg` extended with `Symbol`, `List`, and `Tuple` variants for lenses with richer argument shapes.
- 8 additional built-in lens instances: `Strip`, `Accent`, `Ghost`, `Grace`, `Approach`, `Phrase`, `Noise`, `PushPull`.
- `default_registry()` now contains all 19 historical built-in lens names.
- Helper functions `expect_symbol`, `opt_symbol`, `expect_list`, `opt_list`, `opt_i64`, `opt_f64` for argument extraction.
- `neume-dsl/src/schedule.rs::apply_lens` rewired to dispatch through `neume_lens::default_registry()`. The historical 280-line textual `match` deleted (clean breaking change per R4; we are pre-release, no shims).
- `ScheduleError::LensError { lens, detail }` variant with `E_LENS_APPLY` diagnostic for registry-side errors.
- `expr_to_lens_arg` translator in `schedule.rs` mapping DSL `Expr` to `LensArg`, with constant-folding via the existing `eval_numeric_const` so arithmetic in lens args (e.g. `transpose(2 + 3)`) continues to work.

### Test totals after slice 2

- 19 lens names in registry, all reachable through the DSL pipe operator (`|>`).
- 1800+ workspace tests still passing; no regressions; the pre-existing TUI keymap process-exit SIGSEGV is unchanged (all 9 keymap tests pass before the segfault, which is at shutdown).

### Pending in subsequent slices (Phase 3 extension per R8)

- 5 additional lenses to close the telluric-approximation gap: `density`, `color`, `random_walk`, `glide` (needs Phase 2 `PitchBend` extension first), `choice` (re-registers the existing `WeightedChoice` AST node). Roughly 600 LoC plus law harnesses.
- Motif group-action lenses (`retrograde`, `invert`, `augment`, `diminish`, `rotate`, `permute`) backed by `neume_cat::GroupAction` instances.
- Operad op lenses (`seq`, `par`, `graft`) backed by `neume_cat::Operad`.
- Alignment lenses (`inner`, `outer`, `squeeze`) backed by Pattern's Functor/Monad instances.
- Reduction lenses (`reduce_*`) when `neume-hierarchy` lands (Phase 7c).

## Phase 3 slice 1

### Added

- `registry` module exposing `Lens` trait, `LensRegistry`, `LensArg`, `LensCtx`, `LensError`, and `expect_*`/`opt_*` helpers.
- `instances` module with 11 built-in lens structs implementing `Lens`:
  - `Transpose`, `Octave`, `Delay`, `Repeat`, `Channel` (pitch/timing primitives)
  - `Humanize`, `Swing`, `VinylDrift` (jitter/groove)
  - `FadeIn`, `FadeOut`, `VelocityArc` (dynamic shapes)
- `default_registry()` constructor populating the 11 lenses.
- Integration tests verifying lookup, application, error reporting on unknown name, and error reporting on missing arg.
- `thiserror` dependency for `LensError`.

### Pending in subsequent slices

- 8 additional built-in lens names with richer argument shapes (lists, tuples, symbols): `strip`, `accent`, `ghost`, `grace`, `approach`, `phrase`, `noise`, `push_pull`. Requires `LensArg::List`/`Tuple`/`Symbol` extensions.
- Motif group-action lenses from the Phase 1 plan (`retrograde`, `invert`, `augment`, `diminish`, `rotate`, `permute`) backed by the `neume_cat::GroupAction` instances.
- Operad op lenses (`seq`, `par`, `graft`) backed by `neume_cat::Operad`.
- Alignment lenses (`inner`, `outer`, `squeeze`) backed by Pattern's Functor/Monad instance.
- Reduction lenses (`reduce_*`) when `neume-hierarchy` lands (Phase 7c).
- Rewire `crates/neume-dsl/src/schedule.rs:425-713` to dispatch through the registry instead of the textual `match`. Slice 2.

### Test totals after slice 1

- 11 new unit tests (registry shape, name presence, transpose/delay correctness, unknown-lens error, missing-arg error), all passing.
- Existing neume-lens tests unaffected.
