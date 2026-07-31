# neume-project

`neume-project` owns local-first project specifications, deterministic locks,
resolution diagnostics, content digests, and per-field provenance.

> **Status:** Neume is prerelease. Project schemas may change cleanly without
> compatibility layers.

## Purpose

Use this crate to declare the files and compile-time packages a Neume project
requires, generate a reproducible lock without network access, or inspect that
metadata without starting audio, a WebAssembly engine, or a user interface.

## Highlights

- Strict versioned `.neume-spec.toml` and `.neume-lock.json` schemas.
- Module roots, component and manifest pairs, device and audio profile roots,
  assets, adapter configuration, and native package requirements.
- Canonical ordering and SHA-256 digests for files and directory trees.
- Provenance on every resolved lock field.
- Precise missing, changed, wrong-kind, schema, and metadata diagnostics.
- Atomic same-directory lock replacement.

## Use

```rust
use std::path::Path;

let specification = Path::new("piece.neume-spec.toml");
let lock = neume_project::generate_lock(specification)?;
neume_project::save_lock(Path::new("piece.neume-lock.json"), &lock)?;
neume_project::verify_lock(specification, &lock)?;
# Ok::<(), neume_project::ProjectError>(())
```

The command line application exposes the same operations:

```console
neume project lock piece.neume-spec.toml
neume project metadata piece.neume-spec.toml --lock piece.neume-lock.json
```

## Boundaries

This crate owns declarative references and their resolved lock evidence. The
component manifest remains owned by `neume-ext-contract`; device and audio
profile contents remain owned by their profile crates; mutable mixer,
transport, plugin, and session state remains owned by `neume_live::Project`.

Native package entries are requirements on a selected application build. This
crate records the expected identity, version, digest, capabilities, license,
and permissions. It does not claim that a particular application root has
satisfied them.

Normal dependencies contain no `neume-live`, `neume-rt`, CPAL, Wasmtime, UI,
or protocol crate.

## Documentation

See the [project specification
reference](../../book/src/reference/project-specification.md), the [runtime
project reference](../../book/src/reference/project-format.md), and the [crate
map](../../book/src/reference/crate-map.md).
