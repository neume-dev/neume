# neume-ext

`neume-ext` hosts sandboxed WebAssembly component extensions for Neume pattern
transforms and stateful generators.

> **Status:** Neume is prerelease. The component ABI may change without
> compatibility layers.

## Purpose

Use this crate to activate exactly locked third-party components without
granting them filesystem, network, clock, or ambient-randomness access.

## Highlights

- Project activation against exact `neume-project` locks and manifests owned by
  `neume-ext-contract`.
- Safe locked-path resolution that rejects traversal and symbolic links.
- Atomic publication into the existing `PatternTransformRegistry` abstraction.
- An immutable, duplicate-rejecting registry for stateful Wasm generators.
- Deterministic versioned event and argument encoding.
- Fresh fuel-metered Wasmtime stores for every call.
- No host imports.
- Output validation before events return to Neume.

## Use

Declare each component and its separate manifest in a project specification:

```toml
schema_version = 2

[[components]]
id = "org.example.echo"
component = "extensions/echo.wasm"
manifest = "extensions/echo.toml"
license = "MIT"
permissions = []
```

The manifest names the capabilities implemented by those exact component
bytes:

```toml
schema_version = 1

[[transforms]]
name = "echo"

[generator]
name = "pulse"
```

Generate and save a project lock with `neume-project`, then activate only that
specification and exact lock at the application edge:

```rust
use neume_ext::{ExtensionHost, PatternTransformRegistry};

# fn example() -> Result<(), Box<dyn std::error::Error>> {
let host = ExtensionHost::new(1_000_000);
let activation = host.activate_locked_project(
    std::path::Path::new("piece.neume-spec.toml"),
    std::path::Path::new("piece.neume-lock.json"),
    PatternTransformRegistry::new(),
)?;

assert!(activation.transforms().get("echo").is_some());
assert!(activation.generators().get("pulse").is_some());
assert_eq!(activation.metadata()[0].identity, "org.example.echo");
# Ok(())
# }
```

The base transform registry is the application's complete native selection.
Activation rejects a component whose transform or generator name collides with
that base or with another activated component. No registry becomes observable
until every selected component has passed verification, compilation, import
checks, ABI checks, resource checks, and duplicate checks.

An application that uses `neume-app` can consume the activation with
`ProjectExtensionActivation::into_parts` and pass the returned transform
registry to `ApplicationCompositionRoot::assemble`. The other returned values
are the generator registry and activation evidence. That evidence identifies
kind, locked origin, ABI and manifest versions, license, permissions,
capabilities, and the successfully applied sandbox trust boundary. It is not
an executable registry. The generic application root retains only transform
trait objects. It does not retain the extension host, Wasmtime, project
metadata, or component paths.

Verify the host and locked activation path with:

```sh
cargo test -p neume-ext
```

Start a portable guest from the maintained transform and generator scaffolds
in [`tests/fixtures`](./tests/fixtures). The host tests compile those exact WAT
sources through the public API, so they remain synchronized with the WIT world
and activation path.

## Failure model

Activation distinguishes project and lock failures from unsafe paths, byte
changes during preparation, invalid manifests, host compilation and import
failures, ABI mismatches, resource limits, and duplicate exported names.
Component calls continue to use the existing fuel, memory, table, instance,
payload, event, argument, and state ceilings in `HostLimits`.

Project `permissions` and `license` values are exact locked policy metadata.
They must match the verified specification, but they do not create host
authority. The Wasm linker remains empty, so filesystem, network, clocks,
ambient randomness, WASI, and other imports are denied.

## Boundaries

Extensions operate on materialized patterns. They cannot bypass package
contracts, structural validation, or runtime safety boundaries.

`neume-ext-contract` owns the metadata-only manifest schema and exact ABI
identity. `neume-project` owns the project schema, lock generation, and
metadata-only inspection. `neume-ext` consumes those public results and owns
verified Wasm activation, fuel limits, calls, and output validation. Native
packages remain compile-time application dependencies and never enter this
Wasm ABI.

## Documentation

See the [`neume-ext-contract` documentation](../neume-ext-contract/README.md),
the [package activation reference](../../book/src/reference/package-activation.md),
the [transform catalogue](../../book/src/reference/transforms.md), and the
[crate map](../../book/src/reference/crate-map.md).
