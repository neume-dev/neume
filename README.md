# Neume

Neume is a language and live performance environment for composing music.
Write a piece in `.neu`, listen through the built-in synth, rearrange its
clips in the terminal, or export a score for another tool.

> **Status:** Neume is prerelease. APIs, schemas, project files, and `.neu`
> syntax may change cleanly without compatibility layers.

## Why Neume

Suppose you want to write a bass line that follows a sixteen-bar harmonic
form. You can supply every note, or let a tonal package choose from
candidates under the constraints you give it. Neume calls that step
*realization*. You can inspect the choices, then look at the schedule
for playback or export. The same structural machinery can work with
an ordered pitch series, a spectrum, or the roles of a cyclic ensemble.
[Architecture](book/src/explanation/architecture.md) ·
[Structural system](book/src/reference/structural-system.md)

## Quick start

Neume currently targets Rust 1.97 or newer.

```sh
git clone https://github.com/neume-dev/neume
cd neume
cargo build --release --locked -p neume-cli -p neume-tui
```

Ask the compiler to parse and schedule a fugue from the book.

```sh
cargo run --release --locked -p neume-cli -- parse \
  examples/book/fugue/04-complete-fugue.neu
```

Render thirty seconds through the built-in synth and open the WAV in
your audio player. This step needs no audio device or profile.

```sh
cargo run --release --locked -p neume-cli -- play \
  examples/book/fugue/04-complete-fugue.neu \
  --output /tmp/neume-fugue.wav \
  --seconds 30
```

To see the timeline and edit the source, open a composition in the
terminal.

```sh
cargo run --release --locked -p neume-tui -- \
  examples/compositions/microhouse_d_dorian.neu
```

To perform it live, choose an audio device in a profile and pass
`--audio-profile PROFILE.toml` after the source path. A verified project lock
can also select the profile. [Audio profiles](book/src/reference/audio-profiles.md)

No Neume release has been published yet. The release plan uses GitHub
archives for the CLI and TUI, PyPI for Python wheels, the VS Code
Marketplace for the editor extension, and crates.io for the public Rust
crates. Each GitHub artifact is covered by the release's `SHA256SUMS` file.

The supported release hosts are Linux x86-64, macOS Intel, macOS Apple
silicon, and Windows x86-64. Python wheels require Python 3.10 or newer. The
extension requires VS Code 1.91 or newer. Other targets can be explored through
source builds but are not part of the release matrix.

Each platform-specific VSIX bundles the matching `neume-lsp` binary. The
extension therefore installs compiler diagnostics, completion, navigation,
formatting, semantic tokens, and registry-backed package help together with
syntax highlighting and the `neume Dark` theme.

See [Install and set up](book/src/how-to/install.md) for platforms, source
builds, Python environments, shell completions, and troubleshooting. See the
[release artifact reference](book/src/reference/release-artifacts.md) for the
exact platform matrix and [the prerelease upgrade
guide](book/src/how-to/upgrade-prerelease.md) before moving between versions.

## Documentation

Start the [Neume book](book/src/index.md) with
[Your first sound](book/src/tutorials/01-first-sound.md), then choose a
[tutorial](book/src/tutorials/index.md) by the kind of piece you want
to make. The [how-to guides](book/src/how-to/index.md) cover specific tasks
like recording, routing MIDI, and authoring a package.

Use the [feature map](book/src/reference/feature-map.md) to look up a feature,
the page that explains it, and the concepts it builds on. The
[examples](examples/README.md) include small language programs, complete
compositions, and integration fixtures.
[Host and device integrations](book/src/reference/integration-contracts.md) ·
[Score sharing on AT Protocol](book/src/reference/score-sharing.md)

When you need a keyboard-only or silent workflow, use
[Use Neume without relying on audio or the TUI](book/src/how-to/use-neume-nonvisually.md).
The [accessibility status](book/src/reference/accessibility.md) records what
we've exercised and which workflows still need external acceptance.

## Workspace map

Development is organized across 54 workspace crates.

### Structural and algebraic foundations

- `crates/neume-core`: immutable events, patterns, timelines, voices,
  sections, compositions, and albums.
- `crates/neume-structure`: theory-indexed identities, contexts, diagrams,
  regions, analyses, correspondences, and derivations.
- `crates/neume-cat`: categorical traits and bounded law checkers.
- `crates/neume-analysis`: registered musical feature analyzers.
- `crates/neume-constraint`: reusable multi-voice constraints.
- `crates/neume-solve`: finite-domain score solving.
- `crates/neume-stoch`: reproducible stochastic kernels and walks.
- `crates/neume-features`: the nine shared feature-axis records.
- `crates/neume-transform`: typed structural transform terms and traces.
- `crates/neume-realize`: deterministic candidate search, correspondence,
  provenance, and materialization plans.
- `crates/neume-hierarchy`: free event hierarchies and reductions.
- `crates/neume-ornament`: tuning-aware ornament realization.
- `crates/neume-effect`: typed effect terms and handler composition.

### Packages and registries

- `crates/neume-package`: certified package contracts and immutable
  registries.
- `crates/neume-tonal`: spelling-aware Western tonal structures and
  realization.
- `crates/neume-serial`: pitch-class sets and ordered serial structures.
- `crates/neume-spectral`: exact-ratio lattices and spectral models.
- `crates/neume-modal`: directional modal and melodic frameworks.
- `crates/neume-cyclic`: cyclic hierarchies and complementary ensembles.
- `crates/neume-genres`: genre and tradition recipe data.
- `crates/neume-recipe`: recipe resolution and checked bundle construction.
- `crates/neume-corpus`: validated repertoire ingestion and feature pooling.
- `crates/neume-steer`: objective-guided transform exploration.

### Language, bridges, and output

- `crates/neume-grammar`: tree-sitter grammar for `.neu`.
- `crates/neume-dsl`: AST, parser, canonical formatter, expansion, checking,
  realization, and scheduling.
- `crates/neume-pattern-transform`: one-way transforms over materialized
  patterns.
- `crates/neume-ext-contract`: metadata-only component manifest and ABI
  contract.
- `crates/neume-ext`: fuel-metered WebAssembly transform extensions.
- `crates/neume-foreign`: grammar adapters plus capability-indexed score,
  pattern, transform, tuning, harmony, routing, and automation routes with
  explicit complements, losses, and downstream evidence.
- `crates/neume-panproto`: generalized structural schemas and strict wire
  adapters.
- `crates/neume-olog`: finite olog presentation graphs and queries.
- `crates/neume-history`: schema-level composition history and merge.
- `crates/neume-output`: MIDI, MPE, MusicXML, and Reaper writers.
- Continuous pitch gestures remain target independent until the built-in
  synth, ordinary MIDI, or MPE adapter realizes them with explicit capability
  and approximation evidence.

### Runtime and applications

- `crates/neume-app`: generic immutable application composition root.
- `crates/neume-standard`: the repository's six-package standard assembly and
  realization adapters.
- `crates/neume-project`: project specifications, deterministic locks,
  content digests, resolution diagnostics, and per-field provenance.
- `crates/neume-bundle`: checked deterministic transport for exact owner
  documents, locked distributable content, and external host requirements.
- `crates/neume-bus`: typed routing and colored-operad substitution.
- `crates/neume-engine`: portable transport, scheduling, built-in synthesis,
  audio effects, click synthesis, and clip playback.
- `crates/neume-sdk`: prepared callback rendering through a bounded C ABI.
- `crates/neume-atproto`: Panproto-checked score sharing and exact revision import.
- `crates/neume-rt`: real-time I/O, native clock integration, and plugin hosting.
- `crates/neume-dsp`: built-in real-time audio effects and meters.
- `crates/neume-synth`: built-in polyphonic synthesizer and drum engine.
- `crates/neume-live`: tracks, scenes, clips, mixer, and launch runtime.
- `crates/neume-control`: revisioned high-level live application commands,
  owner-backed queries, and bounded subscriptions.
- `crates/neume-ableton-set`: bounded, SDK-decoupled Ableton Live Set
  selection and optimistic patch values.
- `crates/neume-jsonrpc`: bounded Content-Length JSON framing shared by
  protocol edges.
- `crates/neume-devices`: external-device profiles and capability projection.
- `crates/neume-cli`: command-line authoring, inspection, playback, and
  export.
- `crates/neume-lsp`: compiler-backed diagnostics, navigation, completion,
  formatting, semantic tokens, and package help for editors.
- `crates/neume-tui`: interactive composition and performance interface.
- `crates/neume-py`: Python bindings.
- `crates/neume-book-tests`: executable documentation contracts.

The full dependency and responsibility map is in the
[crate reference](book/src/reference/crate-map.md).

## Development

Run the primary workspace gates from the repository root.

```sh
cargo test --workspace --all-features --exclude neume-py
cargo test -p neume-py
cargo check -p neume-py --features extension-module
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
python3 scripts/check-doc-coverage.py
mdbook test book
mdbook build book
```

Read [CONTRIBUTING.md](CONTRIBUTING.md) before changing public APIs, syntax,
schemas, crate boundaries, or persistence formats. Because the project is
prerelease, architectural improvements should be clean changes rather than
compatibility facades.

Project participation and maintenance start with these repository policies:

- [Code of Conduct](CODE_OF_CONDUCT.md), including its confidential conduct
  route;
- [Security Policy](SECURITY.md), including its private vulnerability route;
- [Governance](GOVERNANCE.md), including roles, decisions, appeals, release
  authority, and succession;
- [Support Policy](SUPPORT.md), including current response expectations and
  support boundaries;
- [Dependency and License Policy](DEPENDENCY_POLICY.md); and
- [Releasing Neume](RELEASING.md) for authorized maintainers.

Security and conduct concerns have private reporting paths in their respective
policies. Do not post confidential reports in public issues.

## License

Neume's default workspace and release artifacts are available under the
[MIT License](LICENSE). The optional
[Ableton Link provider](providers/ableton-link/README.md) is a separate nested
workspace licensed under GPL-2.0-or-later and is excluded from the default
dependency graph and SBOM.
