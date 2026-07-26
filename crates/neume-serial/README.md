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

## Use

Work through the executable serial tutorial or test the package directly:

```sh
cargo test -p neume-serial
```

## Boundaries

The crate does not identify unordered sets with ordered rows and does not make
12-EDO a universal pitch representation.

## Documentation

See the [serial tutorial](../../book/src/tutorials/13-serial/index.md) and the
[structural-system reference](../../book/src/reference/structural-system.md).
