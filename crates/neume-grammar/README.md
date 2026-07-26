# neume-grammar

`neume-grammar` packages the tree-sitter grammar for Neume's `.neu` language.

> **Status:** Neume is prerelease. Source syntax may change without
> compatibility parsers.

## Purpose

Use this crate when an editor, parser, or bridge needs the canonical tree-sitter
language and syntax-highlighting queries.

## Highlights

- Generated C parser exposed as a Rust `LANGUAGE` constant.
- Canonical `grammar.js` source and highlight queries.
- Coverage for declarations, expressions, mini-notation, and ergonomic syntax.
- Integration with Panproto's music-grammar registry.

## Use

Rebuild and verify the parser from the workspace:

```sh
cargo test -p neume-grammar
```

See the regeneration guide before changing `grammar.js`.

## Boundaries

This crate recognizes syntax. AST walking, semantic checks, expansion,
formatting, and scheduling live in `neume-dsl`.

## Documentation

See [Rebuild the grammar](../../book/src/how-to/rebuild-grammar.md) and the
[grammar reference](../../book/src/reference/grammar.md).
