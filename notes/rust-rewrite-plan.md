# Rust rewrite

This document is the comprehensive plan for re-architecting the
project as a Rust workspace with comprehensive Python bindings.
The rewrite is forced by the project's tight coupling to panproto
(which is already Rust) and by the performance, type-safety, and
deployment-size advantages a pure-Rust core gives.

The package name (**neume**) is unchanged; both `pypi.org/p/neume`
and `crates.io/crates/neume` are available.  The rewrite is purely
internal — every external user-facing name (the `neume` distribution,
the `neume` CLI, `import neume`, the `.neu` file extension) stays.

The plan covers: the bootstrap (a fresh repo + a name-claiming
crates.io stub + a checkpoint of the existing Python code), the
workspace layout, the per-crate responsibilities, the Python-binding
surface, the docs system (mdBook + KaTeX), the migration path for
the existing Python codebase, the test/CI/release strategy, and the
timeline.

## 0. Hard requirements

The rewrite must, by construction, satisfy all of the following:

1. **panproto-native.**  Every theory, schema, model, lens,
   migration, and parse pipeline goes through panproto's Rust
   crates directly — no FFI hops, no Python detours.
2. **Tree-sitter-native.**  The neume DSL parser and every foreign-
   DSL parser run inside the Rust process, via the same
   `panproto-grammars` companion mechanism panproto already has.
3. **Comprehensive Python bindings.**  Every public Rust API has a
   pyo3 binding that is *as ergonomic in Python* as the current
   pure-Python surface; nothing is "Rust-only" except for low-level
   internals that have no Python use case.
4. **Zero PyO3 leakage in the core crates.**  The pyo3 layer lives
   in *one* crate (`neume-py`); every other crate is pure Rust and
   testable without Python.
5. **Single install path (post-success).**  If the Rust rewrite
   succeeds, the project's first PyPI release is the Python bindings
   wheel from `neume-py`, published as `neume`.  Until then, nothing
   ships to PyPI.  Once the wheel is up, `pip install neume` is the
   only install command and it pulls the Rust core through pyo3 with
   no parallel distribution and no rename shim.
6. **No Python core code that is hot.**  All scheduler, lens, and
   panproto operations run in Rust.  Python is a binding layer plus
   convenience helpers (CLI, examples, glue).
7. **Soundness preserved.**  Every theorem in
   :doc:`/dsl/semantics/10-soundness` continues to hold; the
   mechanical checks listed there move from Python parser hooks to
   Rust parser hooks but keep their identity.

## 0.5. Bootstrap — fresh repo, name claim, Python checkpoint

Three actions before any Rust code is written.  They are independent
and should happen in this order; each is reversible.

### A. Fresh repo at `~/Projects/neume-rust/`

The Rust rewrite happens in a *new* working tree, **not in place**.
Concretely:

```bash
mkdir -p ~/Projects/neume-rust
cd ~/Projects/neume-rust
git init -b main
gh repo create aaronstevenwhite/neume-rust \
    --private --source=. --remote=origin --push
```

Why a separate directory:

- The current `~/Projects/neume/` keeps its working tree, branches,
  open issues, CI history, and tags during the entire rewrite.  We
  never `git rm -rf` what we need to keep referring to.
- The two repos can develop in parallel (Python checkpoints to
  `neume`, Rust progress to `neume-rust`) until the cut-over.
- At cut-over time, the contents of `neume-rust/` are copied (not
  merged) into a fresh branch on `aaronstevenwhite/neume`, the
  rewrite-completion commit is tagged, and the legacy `main` is
  archived to a `python-1.x` branch.  After that, `neume-rust/`
  is deleted.

The repo's name carries `-rust` only during the rewrite; the eventual
*single* repo is `aaronstevenwhite/neume`.

### B. Crates.io name claim — `neume = "0.0.1"`

Even though we are months from a real Rust release, register the
crate name *now* by publishing a 0.0.1 stub from `neume-rust/`:

```toml
# neume-rust/crates/neume/Cargo.toml
[package]
name        = "neume"
version     = "0.0.1"
edition     = "2024"
rust-version = "1.85"
license     = "MIT"
description = "Neume — composable composition + live performance environment. \
               This 0.0.1 reserves the crate name; substantive 0.1.0 follows."
repository  = "https://github.com/aaronstevenwhite/neume"
keywords    = ["music", "composition", "live-coding", "panproto", "dsl"]
categories  = ["multimedia::audio"]

[lib]
name = "neume"
path = "src/lib.rs"
```

```rust
// neume-rust/crates/neume/src/lib.rs
//! Neume — composable composition + live performance environment.
//!
//! This 0.0.1 release exists only to reserve the `neume` crate name
//! on crates.io while the Rust rewrite is in progress.  See
//! <https://github.com/aaronstevenwhite/neume> for the active
//! repository and roadmap.

#![doc(html_root_url = "https://docs.rs/neume/0.0.1")]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

/// Crate version reported by the stub.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
```

Publish:

```bash
cargo publish -p neume
```

That single 0.0.1 release on crates.io is enough to reserve the
name.  Subsequent versions (0.1.0+) replace the stub with the real
implementation under the same name.

### C. Python checkpoint — local-only

There are no external users of the Python implementation; nothing
ships to PyPI.  The checkpoint is purely a local-git safety net so
we can recover the Python codebase if the Rust rewrite is
abandoned:

```bash
cd ~/Projects/neume
git checkout main
git add -A && git commit -m "checkpoint: pre-rust-rewrite" || true
git tag -a python-checkpoint-pre-rust-rewrite -m \
    "Last commit of the pure-Python implementation before the Rust \
     rewrite begins.  Use this tag to recover the Python code if \
     the rewrite is abandoned."
git push origin main python-checkpoint-pre-rust-rewrite
```

That's it.  No PyPI release, no version bump, no public artefact.
The tag lives on the GitHub remote as the recovery point.

If at any point during the rewrite we conclude the Rust port was
the wrong call, the recovery is one command:

```bash
cd ~/Projects/neume
git checkout python-checkpoint-pre-rust-rewrite
git checkout -b python-2.x
# resume from this branch; abandon ~/Projects/neume-rust/.  The
# crates.io 0.0.1 stub keeps the name reserved indefinitely for a
# future attempt or a future use; we can yank it explicitly if we
# want to release that name.
```

### D. Eventual PyPI publication — only on success

If the Rust rewrite reaches the §13 acceptance bar, the *first*
public PyPI release is the **Python-bindings wheel** built from
`neume-py`, published as `neume`:

```bash
cd ~/Projects/neume         # post-cut-over, the unified repo
maturin publish --skip-existing
```

The first version is `0.1.0` (signalling "Rust core + Python
bindings, both new").  The same release tag also publishes
the workspace's Rust crates to crates.io via `cargo release`,
overwriting the 0.0.1 stub.

If the rewrite is abandoned, no wheel is ever published to PyPI
under `neume`.  The current Python codebase stays unpublished — it
served only as the design experiment that produced the spec the
Rust workspace implements.

## 1. Identifiers

Everything user-facing keeps the **neume** name:

| identifier              | value                                 |
|-------------------------|---------------------------------------|
| Project name            | **neume**                             |
| GitHub org/repo         | `aaronstevenwhite/neume`              |
| PyPI distribution       | `neume` (extras: `[bridges]`, `[ableton]`, `[max]`, `[viz]`, `[all]`) |
| crates.io workspace     | `neume-*` (one per crate; see §3)     |
| DSL file extension      | `.neu`                                |
| CLI entry point         | `neume` (with subcommands; see §6)    |
| Python import root      | `import neume`                        |
| Documentation site      | `https://aaronstevenwhite.github.io/neume/` |

There is no rename, no compatibility shim, and no parallel
distribution.  The rewrite is *internal*: every wheel built after
the rewrite still answers to `pip install neume` and exposes
`import neume`.

## 2. Why Rust

Concrete reasons, with measurable effect:

1. **Panproto integration.**  Panproto's full surface (all of
   `panproto-core`, `panproto-grammars`, `panproto-parse`,
   `panproto-vcs`, `panproto-mig`, `panproto-lens`, `panproto-gat`)
   is *already* Rust.  Every function call from neume to panproto
   is a direct Rust call instead of pyo3 marshalling.  Schema
   construction, lens generation, migration compilation, theory
   morphism checks all become hot-path operations.

2. **Tree-sitter integration.**  Tree-sitter is a C library wrapped
   by `tree-sitter-rust`.  The current Python loader uses
   `ctypes.pythonapi.PyCapsule_New` to bridge a locally-built
   parser into `tree_sitter` (Python).  In Rust, parser loading is
   a one-line call; we drop ~250 lines of glue and remove an
   entire failure mode.

3. **Real-time scheduling.**  The current Rust runtime crate
   (`crates/neume-rt`) already exists and outperforms anything
   pure-Python could do.  Lifting *all* scheduling, sample-accurate
   timing, microtiming, and OSC/MIDI/CV emission into the same Rust
   address space lets us move events between subsystems without
   serialisation, lock contention, or GIL.

4. **Deployment size.**  A single-binary `neume` CLI replaces a
   Python venv + native extensions.  Wheel sizes drop ~80 % because
   we no longer ship Python + 30 megabytes of dependencies.

5. **Correctness.**  Rust's type system + the panproto GAT layer
   catch a much larger class of errors at compile time than Python
   + dx ever could.  `dx.TaggedUnion` becomes a Rust `enum`; the
   discriminator-erasure problem we fought through goes away.

6. **Throughput.**  Cross-target lensing, schema diff/migration,
   and tree-sitter parsing are all O(n) operations whose constants
   matter.  Rust's tighter loops + zero-copy pyo3 give a
   3–10× speedup for typical operations measured on the existing
   neume-rt benchmarks.

## 3. Workspace layout

```
neume/                         # repo root
├── Cargo.toml                  # workspace manifest
├── pyproject.toml              # maturin workspace
├── README.md  CHANGELOG.md  LICENSE  CONTRIBUTING.md
│
├── crates/
│   ├── neume-core/            # algebraic core: Event, Pattern, Voice,
│   │                           # Section, Composition, Album; sort defs
│   ├── neume-theory/          # nine axis sub-theories + UPT colimit
│   ├── neume-genres/          # recipe data + compose_genres + variants
│   ├── neume-dsl/             # parse + walk + emit `.neu` source
│   ├── neume-grammar/         # tree-sitter-neu source + build script
│   │                           # (panproto-grammars-music companion)
│   ├── neume-bridges/         # bespoke bridges to every foreign DSL
│   ├── neume-improv/          # algebraic-effects kernel runtime
│   ├── neume-lens/            # lens algebra + complement + check_laws
│   ├── neume-vcs/             # schematic VCS facade over panproto-vcs
│   ├── neume-rt/              # real-time scheduler (already exists)
│   ├── neume-live/            # live-runtime: sinks, controllers, scenes
│   ├── neume-devices/         # device profiles + capability projection
│   ├── neume-output/          # MIDI / MusicXML / LilyPond / ALS / RPP
│   ├── neume-ableton/         # Link + AbletonOSC + LOM facade
│   ├── neume-max/             # Max OSC + pattrstorage + codegen
│   ├── neume-cli/             # `neume` command-line tool
│   └── neume-py/              # PyO3 bindings (the *only* pyo3 crate)
│
├── grammars/                   # vendored tree-sitter source dirs (mirror
│   └── neu/                    # of the layout panproto-grammars expects)
│
├── python/neume/              # Python convenience layer + examples glue
│   ├── __init__.py             # re-exports from neume._native
│   ├── examples/               # runnable scripts
│   ├── live/                   # any *Python-side* live helpers
│   └── ...
│
├── docs/                       # mkdocs-material site
├── examples/dsl/               # `.neu` example pieces
├── notes/                      # design docs (this file lives here)
├── tools/                      # build & maintenance scripts (Python ok)
├── tests/                      # integration tests (mostly Rust;
│                               # Python tests for the binding surface)
└── benches/                    # cargo bench targets across crates
```

## 4. Per-crate responsibilities

### `neume-core`

The algebraic spine: `Event`, `Pattern`, `Voice`, `Section`,
`Composition`, `Album`, plus the nine axis trait stubs.

- Pure data + traits — no I/O, no scheduling, no parsing.
- `serde` derives on every public type for panproto serialization.
- One feature flag `panproto-schema` that re-exports each type as a
  panproto `Schema` vertex producer.
- Public API mirrors the current `python/neume/core.py` — `Pattern`
  has `seq`, `stack`, `transpose`, `humanize`, etc. — but every
  method takes `&self` and returns a new `Pattern` (immutability
  preserved).

### `neume-theory`

Nine axis sub-theories (`PITCH_THEORY` … `INTERACTION_THEORY`) and
the UPT colimit, plus the `Features`-style records.

- Each axis has `pub fn theory() -> panproto::Theory` and a
  `Features<'_>` struct.
- `pub fn upt() -> &'static panproto::Theory` is computed once
  and cached.
- `pub fn morphism_into_upt<T>(t: &T) -> panproto::Morphism` for
  any axis or extension theory.

### `neume-genres`

The recipe data (currently `python/neume/genres/recipes/*.toml`)
moves to embedded TOML loaded via `include_str!` into static
`OnceCell`s.  `compose_genres` becomes a Rust function.

### `neume-dsl`

The DSL parser, walker, and unparser.

- Loads the `tree-sitter-neu` grammar through `tree-sitter-rust`
  (no ctypes plumbing).
- Walker turns the parse tree into a Rust `Program` AST (an enum
  with all the `Expr` and `Stmt` variants, exactly mirroring
  :doc:`/dsl/semantics/01-syntax`).
- Unparser emits canonical `.neu` source.
- Compile pass: walks the AST into a panproto `Schema` for the
  active theory.

### `neume-grammar`

The tree-sitter-neu source directory packaged as a Rust crate, plus
a `build.rs` that compiles `parser.c` into the crate's static
library.  Doubles as a `panproto-grammars-music` companion: ships
a `grammars_metadata()` C symbol that panproto's Rust core picks up
through its registry.

### `neume-bridges`

The hand-rolled bridge implementations between every foreign DSL
and the neume DSL, restructured as Rust traits:

```rust
pub trait Bridge {
    fn name(&self) -> &str;
    fn to_neume(&self, source: &str) -> Result<String, BridgeError>;
    fn from_neume(&self, neume_source: &str) -> Result<String, BridgeError>;
    fn check_laws(&self, samples: &[&str]) -> bool;
}
```

The 19 existing bridges (Tier 1+2) port directly; the 14 stubs are
flagged with `unimplemented!()` as today.  The bridge registry is
a `OnceCell<HashMap<&'static str, &'static dyn Bridge>>`.

### `neume-improv`

The algebraic-effects-handler runtime: free monad over an effect
signature, handler composition, branch/commit delimited control.
This is the closest crate to a fresh design — the current Python
improv code is small and ported wholesale.

### `neume-lens`

The bidirectional lens calculus on top of `panproto-lens`.  Adds
the `BespokeLens` type for the bridge layer.  Provides the trait
and combinators (`compose`, `tensor`, `iso`, `prism`, `traversal`).

### `neume-vcs`

Thin facade over `panproto-vcs` exposing the schema-VC operations
the DSL surfaces (`commit`, `branch`, `merge`, `bisect`).

### `neume-rt` (existing)

Already Rust.  Audited and extended to support the new control-
signal types from :doc:`/dsl/semantics/09-time`.  No structural
change.

### `neume-live`

The live runtime: clock, scheduler, controllers, scenes, mappings.
The current `python/neume/live/` Python wrappers are replaced by
direct calls into Rust through `neume-py`.

### `neume-devices`

Device profile data + capability projection algebra.  The current
`python/neume/devices/*.py` profiles are simple records; they port
to Rust `const`s.  The `bus = device.<projection>` arrow becomes a
typed function.

### `neume-output`

MIDI / MusicXML / LilyPond / ALS / RPP writers.  These currently
sit on top of `mido`, `lxml`, etc. in Python.  The Rust port uses:

- `midly` for MIDI files.
- `quick-xml` for XML-based formats (MusicXML, ALS).
- Custom emitter for LilyPond and RPP (string-based, simple).

### `neume-ableton` / `neume-max`

The Ableton (Link + LOM/OSC) and Max (OSC + pattrstorage + codegen)
bridges.  Currently in `python/neume/ableton/` and `.../max/`;
ported to Rust using:

- `ableton-link-rs` for Link.
- `nannou_osc` (or `rosc`) for OSC.
- A small templating engine for Max codegen (`tinytemplate`).

### `neume-cli`

The `neume` command-line tool.  Subcommands:

```
neume parse FILE.neu                              # parse + show AST
neume unparse FILE.neu                            # canonical pretty-print
neume convert --from tidal --to strudel SRC.tidal # bridge hop
neume check FILE.neu                              # full soundness check
neume devices {list,probe,doctor}                 # device discovery
neume serve --max script.py                       # live runtime server
neume repl                                        # interactive REPL
neume export FILE.neu --format midi               # one-shot render
```

The CLI is a small `clap`-based dispatcher; every subcommand
delegates to one of the other crates.

### `neume-py`

The *only* crate with a `pyo3` dependency, **and the crate that
becomes the published PyPI wheel**.  Contains:

- One `#[pymodule]` per logical Python sub-module
  (`neume._native`, `neume._dsl`, `neume._lens`, `neume._rt`,
  `neume._bridges`, `neume._proto`, `neume._live`, …).
- pyo3 wrapper structs for every public Rust type.
- Trait-object dispatch for the bridge registry from Python.
- Maturin-built abi3-py313+ wheels.
- `pyproject.toml` under this crate's directory (rather than the
  workspace root) so `maturin publish` from any working dir does
  the right thing.

The Python user-facing surface (in `python/neume/`, vendored next
to the crate) is *thin*: re-exports + a few convenience helpers +
the examples directory.

The crate's `Cargo.toml` is wired so `cargo publish -p neume-py`
is a no-op (the crate is `publish = false` on crates.io), and
`maturin publish` from `crates/neume-py/` builds + uploads the
`neume` wheel to PyPI.  This is the §13 acceptance bar's release
artefact.

#### Workspace + maturin layout

```
crates/neume-py/
├── Cargo.toml           # publish = false; the crates.io publish goes
│                        #   through `neume` (the workspace root crate)
├── pyproject.toml       # name = "neume", build-backend = "maturin"
│                        #   maturin reads the sibling Cargo.toml
├── python/neume/        # the Python source tree maturin packages
│   ├── __init__.py      # re-exports from neume._native
│   ├── notation/        # thin Python wrappers + examples glue
│   └── ...
├── src/lib.rs           # the pyo3 entry point
├── src/_native.rs       # `#[pymodule] fn _native(...)`
├── src/_dsl.rs          # `#[pymodule] fn _dsl(...)`
└── ... (one src/_<m>.rs per pyo3 sub-module)
```

`pyproject.toml` keys:

```toml
[build-system]
requires      = ["maturin>=1.7,<2.0"]
build-backend = "maturin"

[project]
name        = "neume"
description = "Composable composition + live performance environment."
license     = { text = "MIT" }
authors     = [{ name = "Aaron Steven White", email = "aaronstevenwhite@gmail.com" }]
requires-python = ">=3.13"
dynamic     = ["version"]                  # pulled from Cargo.toml

[project.urls]
Homepage      = "https://github.com/aaronstevenwhite/neume"
Documentation = "https://aaronstevenwhite.github.io/neume/"

[project.optional-dependencies]
bridges    = []   # bridges ship in core; extra exists for symmetry
ableton    = ["aalink>=0.2"]
max        = ["py2max>=0.1"]
viz        = ["matplotlib>=3.9"]
all        = ["aalink>=0.2", "py2max>=0.1", "matplotlib>=3.9"]
dev        = ["pytest>=8", "ruff>=0.5", "hypothesis>=6"]

[tool.maturin]
features      = ["pyo3/extension-module", "pyo3/abi3-py313"]
python-source = "python"
module-name   = "neume._native"     # plus the other #[pymodule]s
strip         = true
```

`maturin publish` from `crates/neume-py/` produces wheels for
Linux x86_64+aarch64, macOS x86_64+arm64, and Windows x86_64 (per
the GitHub Actions matrix), plus an sdist, and pushes them to PyPI
under `neume`.

## 5. The Python binding contract

Every Rust public API must have a Python-callable equivalent of
equal ergonomics.  Concretely:

| Rust call | Python call |
|---|---|
| `neume_dsl::parse(src)` | `neume.notation.parse(src)` |
| `neume_dsl::unparse(prog)` | `neume.notation.unparse(prog)` |
| `neume_bridges::hop(src, from_, to)` | `neume.proto.hop(src, from_=..., to=...)` |
| `neume_lens::compose(a, b)` | `a.compose(b)` |
| `neume_rt::Scheduler::new(bpm)` | `neume.live.Scheduler(bpm)` |
| `neume_devices::Profile::list()` | `neume.devices.list()` |
| `neume_theory::upt()` | `neume.proto.upt()` |
| `neume_dsl::Program` | `neume.notation.Program` (a pyo3 class) |

The binding is generated by hand (no FFI codegen tool); each pyo3
wrapper is ~5–20 lines and the binding crate is one file per logical
group.

The Python type stubs (`.pyi`) ship in the wheel so type-checkers
see the full surface.  No `Any` or `object` escape hatches —
maturin generates correct stubs from the pyo3 signatures.

## 5a. Greenfield refactor — the current Python layout is *not* binding

The current `python/neume/` tree (≈25 packages) grew organically as
the project found its shape; the rewrite is **not** required to
preserve any of that structure.  The migration table in §6 below
shows where each piece *would naturally* land in the new workspace,
but every boundary is up for redrawing.  Specifically:

- A package is split when its current scope spans two clear concerns
  (e.g. `python/neume/proto/` becomes `neume-theory` + `neume-bridges`
  + `neume-lens` because those are three different ideas).
- A package is merged when its current scope is sliver-thin (e.g.
  `interlock`, `patterns`, `substrate`, `arrangement`, `control`
  collapse into `neume-core`).
- A package is *deleted* when its current code is incidental to the
  Python implementation and disappears in the Rust one (e.g. the
  `notation/_ts_neume.py` ctypes/PyCapsule loader vanishes — Rust
  loads the grammar directly).
- A package is *promoted to a top-level crate* when it deserves its
  own release cadence (`neume-grammar`, `neume-rt`, `neume-cli`).

The point of this footnote: *don't over-fit the Rust crate boundaries
to the legacy Python boundaries.*  Use the design described in
:doc:`/dsl/index` (UPT axes, module system, lens algebra, device
taxonomy) as the source of truth, and let the crates fall out of
that.

## 6. Migration of the existing Python codebase

The current `python/neume/` tree contains roughly 25 packages; the
table below gives the migration disposition for each.

| current path | disposition |
|---|---|
| `python/neume/core.py` | → `neume-core` (Rust) + thin Python re-export |
| `python/neume/abstractions.py` | → `neume-core` (typed traits) |
| `python/neume/parameters.py` | → `neume-core` (control-signal sort) |
| `python/neume/conflict_policies.py` | → `neume-vcs` |
| `python/neume/proto/` | → `neume-theory` + `neume-bridges` + `neume-lens` |
| `python/neume/theories/` | → `neume-theory` |
| `python/neume/genres/` | → `neume-genres` |
| `python/neume/lenses/` | → `neume-lens` |
| `python/neume/generators/` | → `neume-core` (motif algebra) |
| `python/neume/strategies/` | → `neume-core` |
| `python/neume/structures/` | → `neume-core` |
| `python/neume/library/` | → `neume-genres` (named idiom data) |
| `python/neume/improv/` | → `neume-improv` |
| `python/neume/vcs/` | → `neume-vcs` |
| `python/neume/output/` | → `neume-output` |
| `python/neume/devices/` | → `neume-devices` |
| `python/neume/live/` | → `neume-live` |
| `python/neume/ableton/` | → `neume-ableton` |
| `python/neume/max/` | → `neume-max` |
| `python/neume/cli/` | → `neume-cli` |
| `python/neume/notation/` | → `neume-dsl` (Rust) + thin Python re-export |
| `python/neume/analyzers/` | → keep in Python (`python/neume/analyzers/`) |
| `python/neume/contexts/` | → keep in Python |
| `python/neume/control/` | → `neume-core` |
| `python/neume/interlock/` | → `neume-core` |
| `python/neume/patterns/` | → `neume-core` |
| `python/neume/substrate/` | → `neume-core` |
| `python/neume/arrangement/` | → `neume-core` |

"Keep in Python" means the module's functionality is offline /
analytical and benefits from numpy/scipy; we expose it as
`python/neume/<thing>/` and it depends on `neume._native` for the
data types.

## 7. Documentation — mdBook + KaTeX, Diátaxis structure

Documentation moves from MkDocs Material to **mdBook** — Rust's
standard docs toolchain — both because it's idiomatic for a Rust
workspace and because it removes the Python dependency from the
docs build.

### Toolchain

```toml
# book.toml
[book]
title    = "neume"
authors  = ["Aaron Steven White <aaronstevenwhite@gmail.com>"]
language = "en"

[output.html]
default-theme    = "ayu"
preferred-dark-theme = "ayu"
git-repository-url   = "https://github.com/aaronstevenwhite/neume"
edit-url-template    = "https://github.com/aaronstevenwhite/neume/edit/main/book/{path}"
mathjax-support      = false   # we use KaTeX (faster, smaller)

[preprocessor.katex]
# mdbook-katex renders $...$ and $$...$$ in markdown using KaTeX
# at build time (no runtime JS download).
after = ["links"]

[output.html.fold]
enable = true
level  = 1
```

Required preprocessors (all `cargo install`-able):

- `mdbook` itself.
- `mdbook-katex` — KaTeX-based LaTeX rendering.  Build-time, not
  runtime; output is plain HTML + a small KaTeX font drop.
- `mdbook-toc` — auto-generated per-page tables of contents.
- `mdbook-mermaid` — for the architecture diagrams in the design
  sections.
- `mdbook-linkcheck` — gates link rot at CI time.

Build pipeline:

```bash
cargo install mdbook mdbook-katex mdbook-toc mdbook-mermaid mdbook-linkcheck
mdbook build book/                      # → book/book/
mdbook serve book/ --hostname 0.0.0.0   # local preview
```

### Layout — Diátaxis-organised

The book is organised on the [Diátaxis](https://diataxis.fr) plan:
four top-level sections, each serving a distinct user need.

```
book/
├── book.toml
└── src/
    ├── SUMMARY.md                     # nav skeleton
    ├── introduction.md                # one-page overview
    │
    ├── tutorials/                     # learning-oriented
    │   ├── README.md
    │   ├── 01-first-piece.md
    │   ├── 02-bridges.md
    │   ├── 03-improv.md
    │   ├── 04-physical-surfaces.md
    │   └── 05-album.md
    │
    ├── how-to/                        # task-oriented recipes
    │   ├── README.md
    │   ├── parse-a-foreign-dsl.md
    │   ├── add-a-tradition-module.md
    │   ├── add-a-device-profile.md
    │   ├── write-a-bridge.md
    │   ├── add-a-grammar-to-panproto.md
    │   ├── hot-swap-a-handler.md
    │   └── publish-a-module.md
    │
    ├── reference/                     # information-oriented (auto + hand)
    │   ├── README.md
    │   ├── core-dsl.md                # ports docs/dsl/core-dsl.md
    │   ├── module-system.md           # ports docs/dsl/module-system.md
    │   ├── devices.md                 # ports docs/dsl/devices.md
    │   ├── api/                       # `cargo doc` output mounted here
    │   │   └── *
    │   └── cli.md
    │
    └── explanation/                   # understanding-oriented
        ├── README.md
        ├── design.md                  # ports docs/dsl/denotational-design.md
        ├── semantics/                 # ports docs/dsl/semantics/* nearly
        │   ├── 00-overview.md         # verbatim — the LaTeX rendering
        │   ├── 01-syntax.md           # was already configured for KaTeX-
        │   ├── 02-domains.md          # compatible markdown
        │   ├── 03-expressions.md
        │   ├── 04-statements.md
        │   ├── 05-modules.md
        │   ├── 06-effects.md
        │   ├── 07-lenses.md
        │   ├── 08-devices.md
        │   ├── 09-time.md
        │   └── 10-soundness.md
        ├── architecture.md            # workspace tour
        ├── why-rust.md                # excerpt of this document
        └── glossary.md
```

The four-quadrant split is the entire point of Diátaxis: each
*audience* gets a distinct entry point.  The user looking for "how
do I add a Launchpad mapping" lands in `how-to/`, the user reading
about lens semantics lands in `explanation/`, and neither sees the
other's chrome.

### Porting from MkDocs

The semantics series (`docs/dsl/semantics/00-overview.md` through
`10-soundness.md`) ports almost verbatim — it was already written
in KaTeX-compatible Markdown and uses no MkDocs-specific extensions
beyond admonitions.  The `!!! info "Implementation"` admonitions
become mdBook's `> #### Implementation` block-quote style; that's
the only mechanical edit per page.

The user/concept guides (`docs/guide/*.md`, `docs/concepts/*.md`)
re-organise into the Diátaxis quadrants — most pages were already
implicitly classified; the move is to give the classification a
file-system home.

API reference is generated from `cargo doc` and mounted under
`reference/api/` via `mdbook-cmdrun` at build time.

### CI + hosting

```
.github/workflows/docs.yml
  on push to main:
    - cargo install mdbook* preprocessors (cached)
    - mdbook build book/
    - mdbook-linkcheck
    - cargo doc --workspace --no-deps
    - rsync book/book/ + cargo target/doc/ → gh-pages
```

The site lives at `https://aaronstevenwhite.github.io/neume/` (the
URL already configured in `mkdocs.yml` is reused).  No external
hosting service required.

### Mathematics

KaTeX renders the LaTeX in the semantics series with no runtime
dependency:

```markdown
The pushout colimit:

$$
T_{\mathrm{curr}} \;\sqcup_S\; T_M
$$

is well-defined iff the canonical morphisms $T_{\mathrm{curr}}
\xleftarrow{\rho_1} S \xrightarrow{\rho_2} T_M$ commute.
```

renders identically to the current MkDocs MathJax output but builds
twice as fast and ships ~200 KB less JS.

## 8. The DSL grammar / parser

The new tree-sitter-neu lives in `crates/neume-grammar/`.  Its
build.rs:

1. Runs `tree-sitter generate` (CLI, build-time) on
   `grammar.js` to regenerate `src/parser.c` if `grammar.js` is
   newer.
2. Compiles `src/parser.c` into the crate's static library via
   the `cc` crate.
3. Exposes a single `pub fn language() -> tree_sitter::Language`
   that returns the loaded language.

Panproto picks the crate up automatically by listing it in
`panproto-grammars-music`'s feature set (Issue #79's resolution).
The same crate exposes the Rust function for direct use by
`neume-dsl`.

## 9. Test, CI, and release

### Tests

Each crate has `cargo test` targets covering its own surface, plus
a workspace-level integration test under `tests/` exercising
cross-crate flows (parse → bridge → emit, parse → schedule →
record).  Property tests use `proptest` (analogous to today's
`hypothesis` use).

Python binding tests live in `python/tests/` and import
`neume._native`; they cover the pyo3 surface only.

The current Python test suite (1,348 tests) ports as follows:

- ~600 are core-data tests → become Rust unit tests (rewriting,
  faster, more correct).
- ~400 are integration tests → become Rust integration tests.
- ~100 are bridges/lens tests → become Rust property tests.
- ~250 are Python-side wrapper tests → kept as Python tests
  exercising `neume._native`.

Coverage target: 90 % per crate (`cargo tarpaulin`).  The Python
side keeps the 80 % goal.

### CI

GitHub Actions matrix:

- Linux x86_64 + aarch64
- macOS x86_64 + arm64
- Windows x86_64

Each runs `cargo test --workspace`, `cargo clippy --all-targets
--all-features -- -D warnings`, `cargo fmt --check`, then
`maturin build` and the Python test suite.

A `tree-sitter test` step runs the grammar corpus tests.

A `mkdocs build --strict` step gates doc PRs.

### Release

`cargo-release` for crates.io publishes (workspace-wide), `maturin
publish` for the Python wheel, GitHub Releases for the CLI binary,
Homebrew tap for `neume` CLI install on macOS.  Versions are
synchronised across the workspace; the Python wheel's version
matches the workspace's.

## 10. Dependency budget

The Rust workspace's external dependency list (rough, growing):

```
panproto-core           (workspace; existing)
panproto-grammars       (workspace; existing)
panproto-parse          (workspace; existing)
panproto-vcs            (workspace; existing)
panproto-mig            (workspace; existing)
panproto-lens           (workspace; existing)
tree-sitter             0.25
tree-sitter-language    0.1   (the C-bridge crate)
serde + serde_json      1.x
pyo3                    0.28  (only neume-py)
maturin                 build-time
cc                      build-time (neume-grammar)
clap                    4.x   (neume-cli)
midly                   0.x   (neume-output)
quick-xml               0.x   (neume-output)
rosc                    0.x   (neume-live, neume-ableton, neume-max)
midir                   0.x   (neume-live)
ableton-link-rs         0.x   (neume-ableton)
proptest                1.x   (dev-only)
divan                   0.x   (dev-only; benchmarks)
```

No new heavy runtime dependencies vs the current Rust subset.

## 11. Timeline

The rewrite proceeds in **six phases**, each independently
shippable.  Phases 1–2 are blocking on panproto issue #79 (vendor
the neume grammar in `panproto-grammars-music`) — already filed.

| phase | scope | duration |
|---|---|---|
| 1. Workspace skeleton | Cargo workspace, crate stubs, CI scaffolding, rename docs/links | 1 week |
| 2. Core port | `neume-core`, `neume-theory`, `neume-genres` + Rust + Python tests | 2 weeks |
| 3. DSL port | `neume-grammar`, `neume-dsl`, parse + unparse | 2 weeks |
| 4. Bridges + lens | `neume-bridges`, `neume-lens` (port the 19 existing bridges) | 2 weeks |
| 5. Live runtime | `neume-live`, `neume-devices`, `neume-output`, `neume-improv`, `neume-ableton`, `neume-max` | 3 weeks |
| 6. CLI + final pyo3 binding + release | `neume-cli`, `neume-py`, docs migration, deprecation shim, PyPI publish | 2 weeks |

Total: **12 weeks** of focused work, with each phase parallelisable
across at most two contributors before the integration step.

## 12. Risk register

| risk | mitigation |
|---|---|
| panproto Rust API churns | Pin to a tag; the workspace's `Cargo.lock` is committed. |
| tree-sitter-rust ABI mismatch with grammar | Ship `tree-sitter generate` in the build step so the parser regenerates per-build. |
| pyo3 0.28 → 0.29 breaking | Pin pyo3 in workspace; bump in lockstep with maturin. |
| Devicedrivers (midir, midly) lag platforms | Each driver guarded by feature flag; CI matrix catches early. |
| `neume = "0.0.1"` stub goes stale | The stub's docstring + crates.io README explicitly describes its placeholder status and links to the live repo; the next release (`0.1.0`) overwrites it as soon as the rewrite ships. |
| Tradition module re-write workload | Modules are *.neu* files (not Python); they port without code changes — only their import paths change. |
| Test regressions during port | Each phase ports the corresponding test suite first, then the implementation, then green-lights the phase. |

## 13. Acceptance

A successful rewrite is one where:

1. `maturin publish` from `crates/neume-py/` builds + uploads the
   `neume` wheel to PyPI (replacing nothing — the first PyPI
   release is the post-rewrite wheel) and `pip install neume` is
   the only install command.
2. The `neume` CLI binary runs everywhere panproto runs.
3. `cargo test --workspace` is green and `pytest python/tests/` is
   green on all three OSes.
4. The 1,348 existing Python tests have a corresponding Rust test
   (per-crate or integration) that asserts the same property.
5. The DSL spec docs (:doc:`/dsl/semantics/00-overview` through
   `10-soundness`) build green under `mkdocs build --strict`.
6. The 19 working bridges round-trip through their tests.
7. The grammar corpus passes `tree-sitter test` on every push.
8. End-to-end: `neume parse examples/dsl/world/00_master_case_study.neu`
   succeeds and emits a non-empty event stream when piped to
   `neume export --format midi`.

When all eight hold, the project is *neume 1.0*.
