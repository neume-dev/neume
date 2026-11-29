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

## WebAssembly semantic smoke

The same example runs natively and as freestanding WebAssembly. It
parses and highlights the maintained Microhouse and Night Axis scores,
resolves nested imports from a supplied project snapshot, checks a
weighted voice and its transform trace through the application root,
and verifies that a failed edit leaves the sounding revision in place.
The WebAssembly run also checks the syntax-depth diagnostic.

```sh
cargo run --locked -p neume-app --example semantic_wasm_smoke
rustup target add wasm32-unknown-unknown
CC_wasm32_unknown_unknown=clang AR_wasm32_unknown_unknown=llvm-ar \
  cargo build --locked -p neume-app --example semantic_wasm_smoke --target wasm32-unknown-unknown
node --input-type=module - <<'JS'
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
const artifact = 'target/wasm32-unknown-unknown/debug/examples/semantic_wasm_smoke.wasm';
const module = new WebAssembly.Module(readFileSync(artifact));
assert.deepEqual(WebAssembly.Module.imports(module), []);
const { exports } = new WebAssembly.Instance(module);
const firstPage = () => new Uint8Array(exports.memory.buffer, 0, 65536).slice();
const before = firstPage();
assert.equal(exports.main(0, 0), 0);
assert.deepEqual(firstPage(), before);
JS
```

Use a Clang build with the WebAssembly target enabled. On macOS, the
WASI SDK's `clang` and `llvm-ar` can supply the two paths in the build
command. Cargo targets `wasm32-unknown-unknown`, and the application
module links the same Tree-sitter C runtime used by the native build.
The workspace backports the upstream allocator for that WebAssembly
target. [WASI SDK](https://github.com/WebAssembly/wasi-sdk) ·
[Semantic smoke](examples/semantic_wasm_smoke.rs) ·
[Allocator provenance](../../vendor/tree-sitter-language/README.neume.md)

## Documentation

See the [crate map](../../book/src/reference/crate-map.md) and the
[application root source](src/lib.rs).
