# neume-analysis

`neume-analysis` provides registered, certified feature analyzers for Neume
patterns.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate to project a concrete pattern into a declared musical feature
space for inspection, corpus statistics, or objective-guided search.

## Highlights

- Analyzer registry with stable names and feature-axis metadata.
- Built-in pitch, rhythm, contour, density, and motion-oriented analyzers.
- Declared metrics, dimensions, and symmetry properties.
- Finite law checks over representative pattern actions.

## Use

Resolve an analyzer through the registry or call the public scoring surface:

```sh
cargo test -p neume-analysis
```

## Boundaries

Analysis observes material; it does not rewrite source, select realization
candidates, or claim that one feature space is universal.

## Documentation

See [Analysis is not material](../../book/src/explanation/analysis-and-material.md)
and the [crate map](../../book/src/reference/crate-map.md).
