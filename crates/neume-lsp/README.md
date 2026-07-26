# neume-lsp

`neume-lsp` provides compiler-backed editor intelligence for Neume source
files. It speaks the Language Server Protocol over standard input and standard
output.

The server uses the same grammar, typed elaborator, stable source identities,
canonical unparser, and immutable package registry as the Neume command line
application. Package completions and help therefore follow validated package
contracts instead of a separate editor-only catalog.

## Features

- Syntax and typed package diagnostics
- Hover information with inferred types and stable core identities
- Package-aware and local completion
- Go to definition, references, and document-wide rename
- Canonical whole-document formatting
- Semantic tokens
- Package contract help through `neume/packageHelp`

## Run

```console
cargo run -p neume-lsp
```

An editor client should launch the binary and communicate using JSON-RPC
messages framed with `Content-Length` headers.

Query the binary identity without opening a protocol session:

```console
neume-lsp --version
```

The platform-specific VS Code extension bundles the server and launches it
over standard input and standard output. `neume.server.path` is an explicit
development override. It does not change package ownership: package completion
and help still come from the server's immutable application registry.

## Scope

The current server owns open Neume documents in one process. It does not index
unopened projects or resolve references across imported source files. Those
project-wide capabilities belong to later workspace indexing work.
