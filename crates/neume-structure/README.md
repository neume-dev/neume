# neume-structure

`neume-structure` defines Neume's theory-neutral structural music model.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate when musical intent must remain explicit before notation,
instrument choice, tuning, or event materialization.

## Highlights

- Stable typed identities for contexts, entities, relations, analyses,
  transforms, realizations, and packages.
- `MusicalContext`, `MusicalDiagram`, region, analysis, correspondence, and
  derivation carriers.
- Ordered hyper-relations and open extension payloads for package-owned data.
- Deterministic identities and validation suitable for provenance and merge.

## Use

Construct native structural values directly or receive them from a package,
the DSL, or an analysis:

```sh
cargo test -p neume-structure
```

## Boundaries

The crate does not define chords, scales, serial rows, spectra, or cyclic
roles. Those belong to opt-in packages. Panproto wire encoding lives in
`neume-panproto`.

## Documentation

See [Generalized musical structure](../../book/src/explanation/generalized-musical-structure.md)
and the [structural-system reference](../../book/src/reference/structural-system.md).
