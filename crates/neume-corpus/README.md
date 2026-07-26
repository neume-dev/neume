# neume-corpus

`neume-corpus` ingests validated repertoire and pools musical feature
distributions.

> **Status:** Neume is prerelease. Public APIs and persisted corpus formats may
> change without compatibility layers.

## Purpose

Use this crate to turn a collection of parsed scores into reproducible,
serializable sufficient statistics for analysis or steering.

## Highlights

- Corpus manifests and validated source records.
- Grammar-driven score ingestion through `neume-foreign`.
- Registered feature extraction through `neume-analysis`.
- Deterministic pooling and persistence of feature distributions.

## Use

Corpus callers provide explicit sources and analyzer names:

```sh
cargo test -p neume-corpus
```

## Boundaries

This crate owns corpus-level marshalling and statistics. It does not parse
music languages itself or define musical feature semantics.

## Documentation

See [Analysis is not material](../../book/src/explanation/analysis-and-material.md)
and the [crate map](../../book/src/reference/crate-map.md).
