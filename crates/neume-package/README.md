# neume-package

`neume-package` defines the open, certified package contract for extending
Neume with musical models.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate to publish tradition-specific sorts, vocabulary, transforms,
analyses, constraints, policies, realizers, diagnostics, and notation without
adding central dispatch to the core.

## Highlights

- `PackageContract` metadata and `PackageDefinition` implementations.
- Explicit component kinds and stable qualified names.
- Model evidence, categorical certificates, and modeling-limit documentation.
- Scoped review records that reuse contract provenance and modeling limits.
- Deterministic immutable registry snapshots.
- External downstream-package fixture proving registry openness.

## Use

Start with the external-package guide and verify both local and downstream
contracts:

```sh
cargo test -p neume-package
cargo test --manifest-path \
  crates/neume-package/tests/fixtures/external-tradition/Cargo.toml
```

## Boundaries

The registry validates and exposes packages; it does not interpret package
names through hard-coded matches or flatten package objects into MIDI stacks.
Declared review records are validated before registry mutation. An exhaustive
`RegistrySnapshot::review_records` projection fails when any installed package
lacks a complete record, and it never represents cultural authority.

## Documentation

See [Author an external package](../../book/src/how-to/author-external-package.md)
and the [structural-system reference](../../book/src/reference/structural-system.md).
Repository-owned bundled packages also follow the
[package and cultural model review](../../PACKAGE_REVIEW.md).
