# neume-dsl

`neume-dsl` reads `.neu` source and gives applications a parsed program and
scheduled voices.

> **Status:** Neume is prerelease. Source syntax and public APIs may change
> without compatibility layers.

## Purpose

A parsed program tells you what the file says. To hear the piece, the
scheduler also resolves names, expands patterns, and realizes structural
values through the packages selected by the application. You can inspect
these stages separately when a score's output differs from what you expect.

## Highlights

- Tree-sitter-backed parser and typed AST.
- Canonical formatter with parse-format-parse stability.
- Module, macro, package, effect, and transform resolution.
- Structural type checking and provenance-complete realization.
- Generic pattern scheduling and source diagnostics.

## Use

Start with a checked score. `parse` checks the written language and `expand`
prints the core source after desugaring. If you want to see the scheduled
voices, use `inspect` and choose the part of the result you need.

```console
neume parse examples/book/foundations/02-first-track.neu
neume expand examples/book/foundations/02-first-track.neu
```

For a Rust entry point, follow the tests that parse and schedule a score with
its package context. [Structural scheduling tests](tests/structural_scheduling.rs) ·
[Parser and evaluator guide](../../book/src/how-to/parse-and-evaluate.md)

## Boundaries

Packages define their musical objects and realization constraints. The DSL
resolves those declarations and builds material for the engine.

## Documentation

See [Parse and evaluate](../../book/src/how-to/parse-and-evaluate.md) and the
[language reference](../../book/src/reference/index.md).

[MIT license](../../LICENSE)
