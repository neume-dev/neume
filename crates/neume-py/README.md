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
- Scheduling through the same frozen standard package snapshot and traced
  application path used by the CLI.
- Structural event and provenance identities available on every scheduled
  package realization.
- Separate extension-module feature for wheel builds.

## Use

No Neume release has been published yet. After the first tagged prerelease,
install the exact Python package version into an isolated environment:

```sh
python -m venv .venv
source .venv/bin/activate
python -m pip install --pre "neume==0.1.0"
python -c "from importlib.metadata import version; print(version('neume'))"
```

Replace `0.1.0` with the version you intend to use. Do not mix Python bindings
from one prerelease with source, project files, or applications from another.

Develop locally with Maturin:

```sh
python -m pip install "maturin>=1.8,<2" "pytest>=8,<10"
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
of Neume's musical logic. `Schedule.package_registry_id`,
`Schedule.package_registry_revision`, and `Schedule.package_ids` describe the
single frozen `neume-standard` snapshot. `Schedule.trace`,
`Schedule.event_identities`, and `Schedule.provenance_identities` project the
trace and retained structural evidence produced by that shared scheduling
path.

MIDI and MusicXML output use the format-only surface of `neume-output`. The
Python crate does not acquire `neume-live`, `neume-rt`, CPAL, Wasmtime,
protocol servers, CLI, TUI, or LSP dependencies.

## Documentation

See the [crate map](../../book/src/reference/crate-map.md) and the
[workspace documentation](../../book/src/index.md).
