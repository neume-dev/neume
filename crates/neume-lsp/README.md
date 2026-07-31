# neume-lsp

`neume-lsp` provides compiler-backed editor intelligence for Neume source
files over the Language Server Protocol.

> **Status:** Neume is prerelease. Editor protocol behavior and language
> features may change without compatibility layers.

## Purpose

Use this crate when an editor needs the same parser, typed elaborator,
canonical formatter, stable source identities, and immutable package registry
as the Neume command line application.

Package completion and help follow validated package contracts instead of an
editor-only catalog.

## Highlights

- Syntax and typed package diagnostics.
- Hover information with inferred types and stable core identities.
- Package-aware and local completion.
- Go to definition, references, and document-wide rename.
- Canonical whole-document formatting and semantic tokens.
- Package contract help through `neume/packageHelp`.
- Metadata-only project specification and lock inspection through
  `neume/projectMetadata`.
- Standard input and standard output transport with JSON-RPC framing.

## Use

Run the server from a source checkout:

```console
cargo run --locked -p neume-lsp
```

An editor client should launch the process and exchange messages framed with
`Content-Length` headers. Query the binary identity without opening a protocol
session:

```console
neume-lsp --version
```

The target-specific VS Code extension bundles the server and launches it
automatically. `neume.server.path` is an explicit development override. It
does not change package ownership: completion and help still come from the
server's immutable application registry.

## Boundaries

The server owns open Neume documents in one process. It can inspect a
`.neume-spec.toml` file and optionally verify its `.neume-lock.json` through
the metadata-only `neume-project` API. That request does not start audio,
instantiate Wasmtime, or index the referenced source trees.

The server does not index unopened projects or resolve references across
imported source files. Project-wide source indexing is outside the current
contract.

The server does not carry an independent source model or package catalog.
Compiler crates remain authoritative for language meaning.

## Documentation

See the [language server
reference](../../book/src/reference/language-server.md), the [VS Code
installation guide](../../book/src/how-to/install-vscode-extension.md), and
the [workspace documentation](../../book/src/index.md).
