# neume-book-tests

`neume-book-tests` keeps the Neume book's Rust examples executable and
synchronized with their published chapters.

> **Status:** Neume is prerelease. Documentation examples track the current API
> without compatibility layers.

## Purpose

Use this crate when adding or changing Rust code shown in tutorials, how-to
guides, or reference pages.

## Highlights

- Named source regions included directly by mdBook.
- Executable examples for packages, devices, effects, history, ologs, parsing,
  rendering, and composition.
- End-to-end tutorial contracts for serial, spectral, modal, cyclic, tonal
  jazz, and SATB workflows.
- Drift guards for registry inventories, crate READMEs, and CLI documentation.

## Use

Edit the canonical test source rather than copying code into Markdown:

```sh
cargo test -p neume-book-tests
mdbook test book
```

## Boundaries

Artifact-writing tests are opt-in because they create audio or MIDI files.
The ordinary test suite executes the same construction and validation paths
without leaving generated artifacts in the workspace.

## Documentation

See [Verify the book examples](../../book/src/how-to/verify-book-examples.md)
and the [tutorial index](../../book/src/tutorials/index.md).
