# neume-dsl

`neume-dsl` implements the compile-time and structural semantics of the
`.neu` language.

> **Status:** Neume is prerelease. Source syntax and public APIs may change
> without compatibility layers.

## Purpose

Use this crate to parse source, walk the typed AST, resolve imports and
packages, expand ergonomic forms, validate structure, format canonical source,
realize package objects, and schedule materialized voices.

## Highlights

- Tree-sitter-backed parser and typed AST.
- Canonical formatter with parse-format-parse stability.
- Module, macro, package, effect, and transform resolution.
- Structural type checking and provenance-complete realization.
- Generic pattern scheduling and source diagnostics.

## Use

The CLI is the easiest entry point:

```sh
cargo run -p neume-cli -- parse examples/modal_dorian.neu
cargo run -p neume-cli -- fmt examples/modal_dorian.neu
cargo test -p neume-dsl
```

## Boundaries

The DSL wires registered abstractions; it does not own tradition-specific
musical truth or perform audio work.

## Documentation

See [Parse and evaluate](../../book/src/how-to/parse-and-evaluate.md) and the
[language reference](../../book/src/reference/index.md).
