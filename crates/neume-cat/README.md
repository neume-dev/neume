# neume-cat

`neume-cat` defines traits for the algebraic structures used in Neume. It
also provides law checks that record the values tested.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

For a finite group of pitch classes, choose a group check and supply its
carrier. A report tells you whether the tested values
obey the laws in the stated scope. For a complete finite carrier, we can
check every relevant assignment. Larger structures may call for a bound or
a sample.

## Highlights

- Traits for groups, actions, generalized interval systems, lattices,
  operads, functors, monads, comonads, coalgebras, and related structures.
- Exact weighted paths, finite correspondences, projections, and realization
  lifts.
- Reusable bounded law checkers with named witnesses and explicit scope.
- Registration records that distinguish complete, bounded, sampled, and
  unverified claims.

## Use

The external-model test starts with `Zn::<2>::carrier()` and registers a
`check_group_model` call with `LawTestPlan`. Follow that example when you need
to attach both a law report and its scope to a package model. For a single
law family, use the checkers in `laws` directly.
[External package law test](https://github.com/neume-lang/neume/blob/main/crates/neume-cat/tests/law_test.rs) · [Law checkers](https://github.com/neume-lang/neume/blob/main/crates/neume-cat/src/laws.rs)

`neume-cat` is part of Neume's foundational Rust library set.

## Boundaries

These traits and tests describe the structure a model claims. A package gives
that structure musical meaning, and the application handles scheduling.
`neume-panproto` owns the generalized wire codecs for structural values.

## Documentation

See [Theory-indexed diagrams](https://github.com/neume-lang/neume/blob/main/book/src/explanation/theory-indexed-diagrams.md)
and [Verification limits](https://github.com/neume-lang/neume/blob/main/book/src/explanation/verification-limits.md).

[MIT license](https://github.com/neume-lang/neume/blob/main/LICENSE)
