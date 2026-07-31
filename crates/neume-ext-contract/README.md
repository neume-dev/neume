# neume-ext-contract

`neume-ext-contract` owns the metadata-only manifest and ABI identity shared by
Neume WebAssembly extension hosts and project tooling.

> **Status:** Neume is prerelease. Component metadata and ABI contracts may
> change cleanly without compatibility layers.

## Purpose

Use this crate to parse and validate a component manifest without loading a
WebAssembly engine or activating extension code.

## Highlights

- Strict versioned component-manifest schema.
- Exact `neume:ext/transform@1.0.0` ABI identity.
- Canonical versioned transform and generator capability projection.
- No Wasmtime, audio, runtime, UI, or protocol dependency.

## Use

```rust
use neume_ext_contract::Manifest;

let manifest = Manifest::from_toml(
    "schema_version = 1\n[[transforms]]\nname = \"transpose\"\n",
)?;
# Ok::<(), neume_ext_contract::ManifestError>(())
```

## Boundaries

This crate describes one component's exports. It does not describe a project,
activate a component, own an extension catalog, or grant permissions.

## Documentation

See the [project specification
reference](../../book/src/reference/project-specification.md) and the
[`neume-ext` documentation](../neume-ext/README.md).
