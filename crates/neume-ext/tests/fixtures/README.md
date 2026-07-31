# WIT guest scaffolds and rejection fixture

This directory contains the maintained, reusable guests for Neume's checked-in
`neume:ext/transform@1.0.0` WIT world. The host tests load these sources through
public APIs, so a scaffold cannot drift away from the real ABI.

## Transform scaffold

`transpose.wat` implements the required `apply` export without host imports.
It consumes Neume's deterministic request bytes and returns validated event
bytes. `manifest.toml` declares its `wasm-transpose` capability.

Build equivalent binary component bytes with:

```console
wasm-tools parse \
  crates/neume-ext/tests/fixtures/transpose.wat \
  -o transpose.wasm
```

## Stateful generator scaffold

`generator.wat` implements `apply` and the optional `unfold` export. It
advances a one-byte state and emits one note for each requested slice.
`generator-manifest.toml` declares both exported capabilities.

```console
wasm-tools parse \
  crates/neume-ext/tests/fixtures/generator.wat \
  -o generator.wasm
```

Copy one of these guests and its manifest when starting a portable extension.
Declare the resulting component and manifest in a schema version 2 project,
generate an exact lock, and activate it through
`ExtensionHost::activate_locked_project`.

Guests have no filesystem, network, clock, random source, process, or thread
authority. Resource use is bounded by the host, and returned events are
validated before publication.

## Test-only rejection fixture

`loop.wat` intentionally never returns. It is not a scaffold. Its only purpose
is proving that host fuel exhaustion is contained.
