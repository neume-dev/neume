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

- Syntax and typed package diagnostics whose standard messages include parser
  hints and typed remediation.
- Hover information with inferred types and stable core identities.
- Package-aware and local completion.
- Go to definition, references, and document-wide rename.
- Definition and completion across unopened imports in verified module roots.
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

The server owns open documents and one replaceable derived workspace index in
one process. A `neume/projectMetadata` request with an exact verified lock
indexes `.neu` files declared by locked module roots. Definition and
completion follow the existing DSL import resolver into unopened files. A
request without a lock remains metadata-only and does not read source trees.
It also clears any previously derived workspace index.

Locked component completion is metadata, not activation. The response says
that bounded activation is required. The server does not instantiate Wasmtime,
start audio, or mutate project state. Failed or stale candidates do not replace
the last good index.

The server does not carry an independent source model or package catalog.
Compiler crates remain authoritative for language meaning.

Repository protocol tests verify standard diagnostic fields and remediation.
They do not constitute a screen reader test. See the workspace accessibility
status for the current evidence boundary.

## Documentation

See the [language server
reference](../../book/src/reference/language-server.md), the [VS Code
installation guide](../../book/src/how-to/install-vscode-extension.md), and
the [accessibility status](../../book/src/reference/accessibility.md).
