# neume-cat

`neume-cat` supplies the categorical vocabulary and bounded law evidence used
throughout Neume.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate to declare algebraic structure precisely and to test the laws a
musical implementation actually claims.

## Highlights

- Traits for groups, actions, generalized interval systems, lattices,
  operads, functors, monads, comonads, coalgebras, and related structures.
- Exact weighted paths, finite correspondences, projections, and realization
  lifts.
- Reusable bounded law checkers with named witnesses and explicit scope.
- Registration records that distinguish complete, bounded, sampled, and
  unverified claims.

## Use

Package authors normally use the shared law harnesses in their own tests:

```sh
cargo test -p neume-cat
```

## Boundaries

The crate provides mathematical interfaces and evidence, not tradition
vocabulary or runtime scheduling. Generalized structural wire codecs live in
`neume-panproto`.

## Documentation

See [Theory-indexed diagrams](../../book/src/explanation/theory-indexed-diagrams.md)
and [Verification limits](../../book/src/explanation/verification-limits.md).
