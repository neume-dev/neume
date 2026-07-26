# neume-serial

`neume-serial` is Neume's opt-in package for pitch-class sets and ordered
serial structures.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate when membership and order must remain distinct through
transposition, inversion, retrograde, multiplication, partition, and
realization.

## Highlights

- Separate `PitchClassSet` and `OrderedSeries` types.
- EDO-parameterized affine operations.
- Checked group actions delegated to `neume-cat`.
- Set-class analysis, row forms, partitions, and package registration.
- Explicit register paths and event rhythms for opt-in ordered MIDI
  realization.
- Retained source row, derived form, partition, position, and concrete event
  provenance.

## Use

Work through the executable serial tutorial or test the package directly:

```sh
cargo test -p neume-serial
```

A row stays abstract until a realization plan supplies every target:

```neume
use org.neume.theory.pitch_class_set_serial exposing [ordered_series, series_retrograde, register_path, event_rhythm, realization_plan, ordered_midi]
source = ordered_series([0, 1, 4, 2])
row = source |> series_retrograde()
register_target = register_path([60, 64, 67, 72])
timing_target = event_rhythm([0, 240, 600, 960], durations=[180, 300, 180, 420], velocities=[84, 70, 90, 76])
plan = realization_plan(row, source=source, form=:retrograde, parameter=0, partitions=[2, 2], registers=register_target, timing=timing_target)
events = realize(plan, with=ordered_midi(), seed=23)
```

## Boundaries

The crate does not identify unordered sets with ordered rows, infer timing or
register from pitch classes, or make 12-EDO a universal pitch representation.

## Documentation

See the [serial tutorial](../../book/src/tutorials/13-serial/index.md) and the
[structural-system reference](../../book/src/reference/structural-system.md).
