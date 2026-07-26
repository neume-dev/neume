# neume-py

`neume-py` provides Python bindings for Neume composition, parsing, analysis,
transformation, and export workflows.

> **Status:** Neume is prerelease. The Python API may change without
> compatibility layers.

## Purpose

Use this crate when notebooks, research code, or Python applications need
Neume's validated Rust implementations.

## Highlights

- Stable-ABI bindings through PyO3.
- Boundary marshalling for patterns, parsing, transforms, analysis, and output.
- Musical operations delegated to the same Rust crates used by the CLI.
- Separate extension-module feature for wheel builds.

## Use

Develop locally with Maturin:

```sh
maturin develop -m crates/neume-py/Cargo.toml
python -m pytest crates/neume-py/tests
cargo check -p neume-py --features extension-module
```

The release wheel uses Python's stable ABI with Python 3.10 as its minimum
runtime. The wheel workflow builds Linux x86-64, macOS universal2, and Windows
x86-64 artifacts, then installs and tests those artifacts on Python 3.10 and
3.14. It also generates browsable API documentation from the installed wheel,
so source-tree imports cannot mask packaging defects.

## Boundaries

This crate owns Python conversion and exceptions, not a second implementation
of Neume's musical logic.

## Documentation

See the [crate map](../../book/src/reference/crate-map.md) and the
[workspace documentation](../../book/src/index.md).
