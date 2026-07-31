# neume-standard

`neume-standard` provides Neume's repository package selection.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate when an application wants the standard tonal, counterpoint,
serial, spectral, modal, and cyclic packages with their realization adapters.

## Highlights

- Six concrete package selections.
- Existing structural realization and materialization adapters.
- One process-wide immutable standard assembly.
- Convenience ordinary and traced scheduling.
- The same `neume-app` root type used by custom applications.
- An explicit injected-registry assembly seam for application-edge extensions.

## Use

Schedule a program through the process-wide standard assembly:

```rust
let program = neume_dsl::parse(
    "bus synth : synth 'default'\nvoice lead on synth = \"60 62 64\"\n",
)?;
let schedule = neume_standard::schedule(&program)?;
assert_eq!(schedule.voices["lead"].len(), 3);
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Boundaries

This crate defines no second root type. It contains concrete package assembly
only and has no live, runtime, audio, plugin, protocol, UI, or WebAssembly
dependency. Custom package selections belong in `neume-app` callers.

`neume-standard` is also the owner of the default native pattern-transform
selection. An application that has already prepared locked Wasm extensions can
call `assemble_with_transform_registry` with the complete frozen registry.
This keeps Wasmtime and project activation outside both `neume-standard` and
the generic root.

## Documentation

See the [crate map](../../book/src/reference/crate-map.md) and the
[standard assembly source](src/lib.rs).
