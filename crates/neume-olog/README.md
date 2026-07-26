# neume-olog

`neume-olog` builds and queries finite ontology-log presentation graphs for
Neume schemas, theories, packages, and structural artifacts.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate to inspect concepts and named relations, compose registry
presentations, find paths, or render Graphviz DOT.

## Highlights

- Labelled directed multigraph presentation over Panproto schemas.
- Union, slice, rename, intersection, reversal, and transitive closure.
- Theory, registry, architecture, and revision projections.
- Named generalized-architecture queries.

## Use

Inspect the live workspace olog through the CLI:

```sh
cargo run -p neume-cli -- olog concepts --architecture
cargo test -p neume-olog
```

## Boundaries

`Olog` stores a finite presentation graph. It does not materialize every
identity, composite path, or equation and therefore is not itself a checked
category implementation.

## Documentation

See [Generate an olog](../../book/src/how-to/generate-olog.md) and
[Olog projection](../../book/src/explanation/olog-projection.md).
