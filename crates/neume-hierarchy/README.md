# neume-hierarchy

`neume-hierarchy` provides free labelled hierarchies over musical events.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate to represent and fold tree-shaped analyses whose leaves are
events and whose internal nodes name structural groupings.

## Highlights

- Generic `FreeHierarchy<E>` leaf and branch carrier.
- Catamorphic folds and deterministic traversal.
- GTTM, Schenkerian, Narmour, and nested-cyclic reductions.
- Explicit distinction between closed hierarchy values and open operadic
  substitution.

## Use

Build a hierarchy from a pattern through a registered reduction:

```sh
cargo test -p neume-hierarchy
```

## Boundaries

The type represents trees, not shared-subgraph analyses. It does not claim
that every analytical tradition is hierarchical.

## Documentation

See [Free hierarchy and reductions](../../book/src/explanation/free-hierarchy.md)
and [Analysis is not material](../../book/src/explanation/analysis-and-material.md).
