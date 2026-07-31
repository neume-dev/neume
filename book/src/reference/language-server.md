# Language server

`neume-lsp` provides editor intelligence for `.neu` source through the
Language Server Protocol. It reads JSON-RPC messages from standard input and
writes responses and notifications to standard output using
`Content-Length` framing.

Run the server from a workspace checkout:

```console
cargo run -p neume-lsp
```

Editor integration and packaged extension installation are separate concerns.
This chapter specifies the server behavior that an editor client can consume.

## Compiler ownership

The server delegates source meaning to the same components used by the Neume
command line application:

| Editor feature | Source of truth |
| --- | --- |
| Syntax diagnostics and syntax tokens | `neume-grammar` |
| Typed package diagnostics | `neume-dsl` elaboration |
| Hover types and semantic identity | elaborated core expressions and their stable IDs |
| Package completion and help | the immutable application `PackageRegistry` snapshot |
| Project specification metadata | `neume-project` normalization and lock verification |
| Formatting | the canonical `neume-dsl` unparser |
| Local definitions and occurrences | the parsed tree-sitter syntax tree |

There is no second package registry in the language server. Package IDs,
versions, component keys, parameters, applicability notes, remediation,
sources, and modeling limits come from validated package contracts.

## Document synchronization

The server advertises whole-document synchronization. Clients send
`textDocument/didOpen` when a document becomes active and
`textDocument/didChange` with the complete new source after an edit.
`textDocument/didClose` releases the retained parse state and publishes an
empty diagnostic set.

Diagnostics include the client document version. Ranges use UTF-16 code units,
as required by the Language Server Protocol. Syntax failures use the stable
Neume parser diagnostic code. Typed elaboration failures retain package
applicability, remediation, and partial expanded-core details in the
diagnostic `data` field.

## Hover

`textDocument/hover` reports an inferred structural type and stable core
identity for an elaborated local definition. A hover over an installed
package component reports:

- the stable component key and owning package;
- the package-authored summary;
- the applicability statement;
- the recommended remediation; and
- named parameters with their value kinds and required status.

The stable core ID lets clients correlate a source term with later compiler
views even when formatting moves the source range.

## Completion

`textDocument/completion` combines local declarations with component records
from `neume_package::completion_items`. An explicit `use` declaration narrows
package suggestions to the active packages. Completion records include their
package and component identities plus the registry revision in `data`.

The insertion spelling follows the source import:

- an exposed component inserts its short name;
- a non-exposed component inserts `alias.component`; and
- a component from registry-wide discovery inserts its short name so the
  composer can decide which package import to add.

Named component parameters are emitted as editor snippets. Applicability and
bridge requirements remain visible in the completion detail instead of being
silently erased.

## Navigation and refactoring

The following standard requests operate on declarations and references in an
open source document:

- `textDocument/definition`
- `textDocument/references`
- `textDocument/rename`

Rename validates the new spelling against Neume identifier rules and returns
one workspace edit for every indexed occurrence. The server does not rename a
token unless the selected name resolves to a declaration in that document.

Project-wide indexing of unopened imported files is not yet part of this
server. An editor should not present document-local results as a complete
workspace search.

## Formatting

`textDocument/formatting` parses the current document and delegates the result
to the canonical Neume unparser. Invalid documents receive no formatting edit,
which prevents a recovery tree from rewriting incomplete music while a
composer is typing.

## Semantic tokens

`textDocument/semanticTokens/full` classifies namespaces, types, functions,
variables, parameters, strings, numbers, and symbols. Declaration tokens carry
the standard `declaration` modifier. Token positions and lengths use UTF-16
coordinates.

## Package help extension

The custom request `neume/packageHelp` exposes validated package contracts.
Pass either a package ID or a stable component key:

```json
{
  "jsonrpc": "2.0",
  "id": 7,
  "method": "neume/packageHelp",
  "params": {
    "package": "org.neume.tonal.western"
  }
}
```

The result identifies the registry and revision, then returns matching package
documentation, components, provenance sources, and modeling limits. A request
without a package or component filter returns every installed package in
canonical registry order.

## Project metadata extension

The custom request `neume/projectMetadata` inspects a declarative project
specification without starting an audio runtime or WebAssembly engine. Pass an
absolute or server-resolvable specification path and, optionally, a lock path:

```json
{
  "jsonrpc": "2.0",
  "id": 8,
  "method": "neume/projectMetadata",
  "params": {
    "specification": "/music/piece.neume-spec.toml",
    "lock": "/music/piece.neume-lock.json"
  }
}
```

Without `lock`, the result contains the normalized specification,
`"lock_status": "not_supplied"`, and `"lock": null`. Referenced modules,
components, profiles, assets, and adapters may be absent because this form
reads metadata only. With `lock`, the server verifies the specification and
every referenced local byte, then returns the canonical resolved lock with
`"lock_status": "verified"`.

Initialization advertises this request as
`capabilities.experimental.neumeProjectMetadata = true`. The implementation
delegates to `neume-project`, which has no audio, Wasmtime, UI, or protocol
dependency. The request does not cause unopened modules to enter the source
index and does not change the document-local navigation boundary above.

## Protocol verification

The `neume-lsp` integration suite launches the compiled server as a child
process. It performs a framed standard input and output session covering
initialization, diagnostics, hover, completion, definition, references,
rename, formatting, semantic tokens, package help, project metadata, shutdown,
and exit.
