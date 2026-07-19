# Lens catalogue

A *lens* is a function `Pattern<MidiEvent> -> Pattern<MidiEvent>`. Lenses are the workhorses of musical transformation in neume: timing wobble, swing, fades, accents, ghosts, transposition, repeat, strip, parameter-driven shapes. The lens registry lives in [`crates/neume-lens/src/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-lens) and is wired into the DSL through [`crates/neume-lens/src/instances.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-lens/src/instances.rs).

This page enumerates the registry by name with the signature each lens accepts in the DSL (the LensArg shape), what it does, and where the implementation lives.

The pipe `|>` is the application operator: `pattern |> lens` is the lens applied to the pattern. See [Reference: composition operators](./composition-operators.md). Multiple arguments after the lens name are positional.

## Catalogue (twenty-one core lenses)

### `transpose(semitones: i32)`
Shift every event's pitch by `semitones`. Negative numbers transpose down. Source: [`instances.rs#Transpose`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-lens/src/instances.rs).

### `octave(octaves: i32)`
Shift every event by `octaves * 12` semitones. Convenience over `transpose`.

### `delay(bars: i32)`
Shift the pattern forward by `bars` bars. The span grows by the offset so subsequent `>>` concatenations stay synced.

### `repeat(n: u32)`
Concatenate `n` copies of the pattern. Span becomes `n * input_span`.

### `channel(n: u32)`
Route every event to MIDI channel `n` (`n & 0xF`). Use to redirect a voice's events to a different channel mid-chain.

### `humanize(timing_ticks: u32, velocity: u32, [seed: u64])`
Uniform timing noise (up to `timing_ticks`) and velocity noise (up to `velocity`). With a seed, deterministic; without, varies per run. Source: [`humanize.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-lens/src/humanize.rs).

### `swing(swing_ticks: i32, [grid: i32 = ppq])`
Shift events on odd positions of `grid`-tick subdivisions by `swing_ticks`. With the default grid (one PPQ = quarter), `swing(15)` produces a classic shuffle at 480 PPQ. Source: [`swing.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-lens/src/swing.rs).

### `fade_in(start_bar: i32, end_bar: i32, min_velocity: u32)`
Linear velocity fade from `min_velocity` to full across `[start_bar, end_bar)`. Events before `start_bar` are clamped to `min_velocity`. Source: [`fade.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-lens/src/fade.rs).

### `fade_out(start_bar: i32, end_bar: i32, min_velocity: u32)`
Mirror of `fade_in`: linear fade to `min_velocity` across the window.

### `velocity_arc(start_bar: i32, end_bar: i32, peak_bar?: i32, min_scale?: f64)`
Crescendo-decrescendo: ramp from `min_scale` of velocity at the edges to full at `peak_bar`. `peak_bar` defaults to 60% of the window; `min_scale` defaults to 0.5.

### `vinyl_drift(amount: u32, [seed: u64])`
Tape / vinyl-style pitch and timing wobble. `amount` controls magnitude.

### `strip(start_bar: i32, end_bar: i32)`
Delete every event in `[start_bar, end_bar)`. Used to punch silence into a window. Source: [`strip.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-lens/src/strip.rs).

### `accent(offsets: [i32], [grid: i32 = ppq/4], [strength: f64 = 1.0])`
Boost velocity on events landing at the given grid offsets. `strength` scales the boost.

### `ghost(positions: [i64], velocity: u32, [grid: i32 = ppq/4], [duration_ticks: i64])`
Insert low-velocity hits at the given grid positions per bar. Ghost notes inherit the bar's modal pitch. Source: [`ghost.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-lens/src/ghost.rs).

### `grace(direction: :before|:after, velocity_scale: f64, offset_ticks: i64)`
Add grace notes a short tick before / after each primary event. Velocity is scaled.

### `approach(scale: [u8], steps: u32)`
Add chromatic or scalar approach tones before each event, ascending or descending into the target.

### `phrase(contour: :SYM, length_bars: u32, strength: f64)`
Apply a phrase contour to event velocity over a window of `length_bars`. Contours: `:breathe` (sine in and out), `:swell` (slow rise, fast tail), `:accent_one` (single-bar accent), and the others defined in [`crates/neume-lens/src/dynamic.rs#DynamicShape`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-lens/src/dynamic.rs). `strength` is the fractional swing on velocity.

### `noise(target: :SYM, amplitude: f64, [seed: u64])`
Uniform noise on a chosen axis: `:onset`, `:velocity`, `:duration`. Used internally by `humanize`.

### `push_pull(offsets: [(i32, i32)], scaling: i32)`
Per-beat micro-timing displacement: a list of `(beat_index, tick_offset)` tuples; events at each beat shift by the offset divided by the scaling factor. The microhouse `el_bass` lens is `push_pull([(0, -3), (1, 2), (2, -2), (3, 1)], 6)`.

### `color(notes: [(i32, f64)], chance: f64, [seed: u64])`
Probabilistic note substitution: with probability `chance`, replace an event's pitch with one of the alternative pitches from `notes` (each tagged with a relative weight).

### `density(notes: [u8], grid: i32, density: f64, velocity: u32, [seed: u64])`
Deterministic-per-seed pattern emission. Generates `density`-fraction of the grid positions filled with the given notes at the given velocity.

### `glide(from: u8, to: u8, over: i32)`
Pitch bend / glide from one pitch to another over a number of ticks. Emits `PitchBend` events alongside the note-ons.

### `random_walk(step: i32, range: (i32, i32), period: u32, [seed: u64])`
A random walk over a value range. Used for parameter automation (CC streams).

## Composition

Lenses are themselves chainable. `lens NAME = __in__ |> A |> B |> C` defines a composite lens equivalent to `pattern |> A |> B |> C`. The `__in__` placeholder is required syntax for the lens-as-pipe form.

```neume
lens micropocket = __in__ |> swing(7, 16) |> humanize(4, 3) |> velocity_arc(0, 16, 10, 0.82)
```

The composite is itself a `Lens` registered under the name `micropocket` and usable in any pipe position.

## Lens laws

Every lens in the catalogue satisfies the lens laws **GetPut**, **PutGet**, **PutPut** in the asymmetric formulation of @foster2007combinators. The law-check pass at [`crates/neume-dsl/src/lens_laws.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsl/src/lens_laws.rs) verifies a long-form lens declaration against the laws at parse time; the built-in registry is law-checked by the property-test harness at [`crates/neume-lens/tests/chained.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-lens/tests/chained.rs).

## Long-form lens declarations

Beyond composite lenses, the DSL has a long-form lens declaration for *bridge lenses* between two sorts:

```text
lens NAME : SOURCE_SORT -> TARGET_SORT where
  PATTERN_LHS -> PATTERN_RHS
  ...
  complement
    LINE
    ...
```

Used to bridge two traditions or two schema variants. The `complement` clause lists information the lens cannot represent in the target sort but carries through as a side-channel. See [Explanation: lenses and round-trip laws](../explanation/semantics/06-lenses.md) for the formal treatment.

## See also

- [Reference: composition operators](./composition-operators.md)
- [Tutorial: drums chapter](../tutorials/03-microhouse/02-drums.md) for a worked use of `humanize`, `swing`, `ghost`, `velocity_arc`, `vinyl_drift`, `push_pull`, `phrase`.
- [Explanation: lenses and round-trip laws](../explanation/semantics/06-lenses.md)
- Implementation: [`crates/neume-lens/src/instances.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-lens/src/instances.rs).
