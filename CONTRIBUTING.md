# Contributing to neume

neume is fully prerelease. Its source language, Rust APIs, schemas, persisted
data, crate boundaries, tools, examples, and documentation are not compatibility
contracts yet.

Before participating, read the [Code of Conduct](CODE_OF_CONDUCT.md),
[Governance](GOVERNANCE.md), [Security Policy](SECURITY.md), and
[Support Policy](SUPPORT.md). Use the private routes in those policies for
conduct and vulnerability reports rather than a public issue.

## Prefer clean breaks

Make the architecture as general and coherent as it needs to be:

- change or remove an existing API or syntax when the better abstraction
  requires it;
- migrate every repository-owned caller, example, test, fixture, snapshot, and
  document in the same change;
- delete the superseded path instead of adding an alias, fallback parser,
  deprecated wrapper, compatibility facade, or permanent source-modernization
  command;
- wire a sound existing abstraction into the new architecture instead of
  discarding it merely because it is not connected yet.

Compatibility code requires an explicit, documented architecture exception.
The exception must name the external prerelease artifact that cannot be
regenerated and the date or milestone when the compatibility path will be
removed.

## Architecture changes

Use the contributor architecture index to find the accepted design
records and current owners for structure, language semantics, live
control, and integrations. [Architecture for contributors](docs/architecture/README.md)

Before adding a package to a repository-owned assembly or changing a package's
substantive musical model, follow the
[Package and Cultural Model Review](PACKAGE_REVIEW.md). The review must travel
with the existing `PackageContract`; do not add a parallel metadata file or a
central tradition list.

In a change description, answer:

1. What user or maintainer need does the change address?
2. Which existing abstraction does it reuse or generalize?
3. Which obsolete implementation, syntax, fixture, or document does it delete?
4. Which laws, round trips, examples, and real-time boundaries verify the new
   behavior?

For a package-model change, also identify the affected scope, provenance,
terminology, consultation status, license, fixtures, maintainer responsibility,
and correction or removal path.

Delete superseded paths in the same change when their callers have
migrated. Document any architecture exception with the requirements
above.

## Issues and pull requests

Use the [issue chooser](https://github.com/neume-dev/neume/issues/new/choose)
to report a bug, point out a documentation gap, or propose a change. Keep
examples shareable and use the [security policy](SECURITY.md) for private reports.

Use an engineering plan for work that spans owners or needs a design
decision. Link implementation issues as sub-issues and record what would
show that each phase works. Use a release milestone when the work belongs
to a specific release.

Use the [pull request template](.github/pull_request_template.md) when opening
a PR on GitHub or from the command line. Include the checks you ran and what
they showed. When a change affects musical output or live behavior, give
reviewers enough about the fixture and setup to reproduce the result.

## Commit subjects and pull request titles

Use the same form for both.

```text
type(scope): imperative summary
```

Pick the type by what changes. Use `feat` for a new capability, `fix` for a
bug, `docs` for reader-facing documentation, and `perf` for a measured
performance change. Use `refactor`, `test`, `build`, `ci`, `chore`, `style`, or
`revert` for the corresponding maintenance work.

Name the owning crate without the `neume-` prefix, such as `dsl`, `rt`, or
`tui`. Use a stable surface such as `book`, `cli`, `github`, `ci`, or
`release` for changes owned at that level. For a change across several crates,
choose the scope that describes the behavior a reader will look up. Start
the summary with a verb and leave off the final period.

```text
feat(dsl): expose a package's named transforms
fix(rt): honor zero-input CLAP instruments
docs(book): render bibliography citations
```

Leave a blank line before any commit body. Use the body to explain a decision
or a migration and use a trailer such as `Refs: #42` to point to related work.
For a breaking change, put `!` before the colon and explain how to migrate in a
`BREAKING CHANGE:` footer. When a pull request is squashed, carry its scoped
title and any migration footer into the resulting commit. [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/)

## Validation

Run the checks relevant to the edited crates and artifacts. Before merging a
workspace-wide change, run at least:

```console
cargo fmt --all --check
cargo test --locked --workspace --all-features --exclude neume-py
cargo test --locked -p neume-py
cargo check --locked -p neume-py --features extension-module
cargo deny --locked check licenses sources
cargo audit --deny warnings --file Cargo.lock
cargo audit --no-fetch --deny warnings --file fuzz/Cargo.lock
cargo audit --no-fetch --deny warnings --file providers/ableton-link/Cargo.lock
python3 scripts/check-doc-coverage.py
mdbook build book
mdbook test book
git diff --check
```

`CI required` runs on Ubuntu for pushes to `main`, pull requests, and the
merge queue. It checks formatting, repository and editor contracts, and the
core, portable engine, and application unit tests. Use this check in the
branch protection or merge queue rules for `main`.

Full CI runs each Monday and before a release. You can also dispatch it from
the Actions tab. It runs workspace Clippy, dependency audits, WebAssembly and
browser checks, the book build, and tests on Linux, macOS, and Windows. These
test jobs exercise the workspace's Rust doctests and test the Python
bindings as a Rust library. Linux also builds and installs a debug wheel,
runs the Python API tests, and compares its MIDI output with the Rust CLI.
The macOS and Windows jobs compile the extension module. Linux also runs the
shared C ABI checks, verifies the DAW exports, and starts a Dockerized PDS for
the score-sharing rehearsal. On Ubuntu, install `libasound2-dev` and
`pkg-config` before compiling the audio features. The AT Protocol guide gives
the local rehearsal commands. [Run the AT Protocol rehearsal](integrations/atproto/README.md)

Generated grammar artifacts, snapshots, book examples, and rendered examples
must be regenerated or updated whenever their source of truth changes.

Dependency additions and upgrades must also follow the
[dependency and license policy](DEPENDENCY_POLICY.md). The policy pins the
locally reproducible tool versions and documents how to request a narrowly
scoped license or source exception.

## Hardening checks

Coverage, hardening, and performance run on their own weekly schedules. You
can dispatch each workflow when you need its results on a branch.

The isolated [fuzz workspace](fuzz/README.md) owns targets for every untrusted
parser boundary. Compile all targets after changing one of those boundaries:

```console
cargo check --manifest-path fuzz/Cargo.toml --bins
```

The hardening workflow also interprets suitable safe Rust kernels under Miri
and runs the Wasm extension and plugin-host smoke suites under Address
Sanitizer. These jobs use the nightly toolchain pinned in
`.github/workflows/hardening.yml`; the normal workspace contract remains Rust
1.97.

The coverage workflow runs the behavioral suite with branch instrumentation
and publishes machine-readable JSON, a browsable HTML report, and a text
summary as one workflow artifact. Coverage is diagnostic evidence. It does not
replace law checks, round trips, executable examples, or musical acceptance
tests, and the workflow deliberately has no percentage gate.

## Releases

Apply the `release-candidate` label to run full CI, construct tag-equivalent
artifacts, and check their installation on a release pull request. Publication requires a
protected tag and environment approval. Maintainers should follow
[Releasing Neume](RELEASING.md) for version identity, environment setup,
artifact verification, tag creation, and failure handling. Merge and release
authority are defined by [Governance](GOVERNANCE.md), and unresolved private
security reports must be assessed under the [Security Policy](SECURITY.md)
before publication.
