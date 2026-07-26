# Changelog

## Unreleased: Phase 3 slice 2

### Added

- `PatternTransformArg` extended with `Symbol`, `List`, and `Tuple` variants for transforms with richer argument shapes.
- 8 additional built-in transform instances: `Strip`, `Accent`, `Ghost`, `Grace`, `Approach`, `Phrase`, `Noise`, `PushPull`.
- `default_registry()` now contains all 19 historical built-in transform names.
- Helper functions `expect_symbol`, `opt_symbol`, `expect_list`, `opt_list`, `opt_i64`, `opt_f64` for argument extraction.
- `neume-dsl/src/schedule.rs::apply_transform` rewired to dispatch through `neume_pattern_transform::default_registry()`. The historical 280-line textual `match` deleted (clean breaking change per R4; we are pre-release, no shims).
- `ScheduleError::PatternTransformError { transform, detail }` variant with `E_TRANSFORM_APPLY` diagnostic for registry-side errors.
- `expr_to_transform_arg` translator in `schedule.rs` mapping DSL `Expr` to `PatternTransformArg`, with constant-folding via the existing `eval_numeric_const` so arithmetic in transform args (e.g. `transpose(2 + 3)`) continues to work.

### Test totals after slice 2

- 19 transform names in registry, all reachable through the DSL pipe operator (`|>`).
- 1800+ workspace tests still passing; no regressions; the pre-existing TUI keymap process-exit SIGSEGV is unchanged (all 9 keymap tests pass before the segfault, which is at shutdown).

### Pending in subsequent slices (Phase 3 extension per R8)

- 5 additional transforms to close the continuous-gesture approximation gap: `density`, `color`, `random_walk`, `glide` (needs Phase 2 `PitchBend` extension first), `choice` (re-registers the existing `WeightedChoice` AST node). Roughly 600 LoC plus law harnesses.
- Motif group-action transforms (`retrograde`, `invert`, `augment`, `diminish`, `rotate`, `permute`) backed by `neume_cat::GroupAction` instances.
- Operad op transforms (`seq`, `par`, `graft`) backed by `neume_cat::Operad`.
- Alignment transforms (`inner`, `outer`, `squeeze`) backed by Pattern's Functor/Monad instances.
- Reduction transforms (`reduce_*`) when `neume-hierarchy` lands (Phase 7c).

## Phase 3 slice 1

### Added

- `registry` module exposing `PatternTransform` trait, `PatternTransformRegistry`, `PatternTransformArg`, `PatternTransformContext`, `PatternTransformError`, and `expect_*`/`opt_*` helpers.
- `instances` module with 11 built-in transform structs implementing `PatternTransform`:
  - `Transpose`, `Octave`, `Delay`, `Repeat`, `Channel` (pitch/timing primitives)
  - `Humanize`, `Swing`, `VinylDrift` (jitter/groove)
  - `FadeIn`, `FadeOut`, `VelocityArc` (dynamic shapes)
- `default_registry()` constructor populating the 11 transforms.
- Integration tests verifying lookup, application, error reporting on unknown name, and error reporting on missing arg.
- `thiserror` dependency for `PatternTransformError`.

### Pending in subsequent slices

- 8 additional built-in transform names with richer argument shapes (lists, tuples, symbols): `strip`, `accent`, `ghost`, `grace`, `approach`, `phrase`, `noise`, `push_pull`. Requires `PatternTransformArg::List`/`Tuple`/`Symbol` extensions.
- Motif group-action transforms from the Phase 1 plan (`retrograde`, `invert`, `augment`, `diminish`, `rotate`, `permute`) backed by the `neume_cat::GroupAction` instances.
- Operad op transforms (`seq`, `par`, `graft`) backed by `neume_cat::Operad`.
- Alignment transforms (`inner`, `outer`, `squeeze`) backed by Pattern's Functor/Monad instance.
- Reduction transforms (`reduce_*`) when `neume-hierarchy` lands (Phase 7c).
- Rewire `crates/neume-dsl/src/schedule.rs:425-713` to dispatch through the registry instead of the textual `match`. Slice 2.

### Test totals after slice 1

- 11 new unit tests (registry shape, name presence, transpose/delay correctness, unknown-transform error, missing-arg error), all passing.
- Existing neume-transform tests unaffected.
