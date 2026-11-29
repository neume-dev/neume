# neume-app

`neume-app` defines the generic application composition boundary for Neume.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate to assemble caller-selected package definitions and structural
realization adapters into one immutable `ApplicationCompositionRoot`.

## Highlights

- The workspace's single application root type.
- Complete `BundledPackage` installations.
- Deterministic dependency-ordered assembly.
- Immutable package registry snapshots.
- A complete caller-injected pattern-transform registry.
- Package-aware ordinary and traced scheduling.
- Revisioned source editing, bounded checkpoints, disk conflicts, and
  separate compiled and sounding revisions.

## Use

Construct a root explicitly from a registry identity and complete packages:

```rust
use neume_app::{ApplicationCompositionRoot, BundledPackage};
use neume_package::RegistryId;
use std::sync::Arc;

# fn package() -> neume_package::PackageDefinition { unimplemented!() }
let root = ApplicationCompositionRoot::assemble(
    RegistryId::new("org.example.application")?,
    [BundledPackage::new(package())],
    Arc::new(neume_pattern_transform::PatternTransformRegistry::new()),
)?;
println!("{} package(s)", root.packages().packages().count());
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Boundaries

This crate selects no musical tradition, package, or built-in transform set.
The caller supplies the complete transform registry during its one assembly
operation. The root stores ordinary transform trait objects and has no live,
audio, plugin, protocol, UI, project, extension-host, or WebAssembly
dependency.

## Documentation

See the [crate map](../../book/src/reference/crate-map.md) and the
[application root source](src/lib.rs).
