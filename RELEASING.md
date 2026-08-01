# Releasing Neume

Neume is prerelease software. A release tag publishes a coherent snapshot, but
does not promise compatibility for the language, Rust APIs, Python APIs,
schemas, project files, or editor protocol.

This guide is for maintainers. Users should follow the installation and upgrade
guides in the book. Release authority and conflict handling follow
[GOVERNANCE.md](GOVERNANCE.md). Private vulnerability status and emergency
escalation follow [SECURITY.md](SECURITY.md). Public release questions use the
boundaries in [SUPPORT.md](SUPPORT.md), and release coordination remains subject
to the [Code of Conduct](CODE_OF_CONDUCT.md).

## Release identity

Every workspace package, the Python distribution, and the VS Code extension
use one version. A release tag has the form `vMAJOR.MINOR.PATCH` and must match
that version exactly.

The release workflow rejects a mismatched tag before building artifacts.
`scripts/generate-release-notes.sh` applies the same check locally and
constructs notes from conventional commit subjects since the previous tag.

## Repository configuration

Configure these GitHub environments before the first tag:

| Environment | Purpose | Required configuration |
| --- | --- | --- |
| `pypi` | Publish stable ABI wheels | PyPI trusted publisher for this repository and workflow |
| `crates-io` | Publish foundational Rust crates | `CARGO_REGISTRY_TOKEN` environment secret |
| `vscode-marketplace` | Publish the VSIX | `VSCE_PAT` environment secret |
| `github-pages` | Publish the Rust book and Python API | GitHub Pages source set to GitHub Actions |

The workflow uses the repository `GITHUB_TOKEN` to create the GitHub
prerelease. Its job receives `contents: write` only after every construction
job succeeds.

## Dry run on a pull request

Every pull request to `main` runs the complete construction path without
publishing. Confirm that it produces:

- four CLI and TUI archives with adjacent SHA-256 files;
- Linux, macOS universal, and Windows Python wheels;
- four inspected, target-specific VSIX files;
- the Rust book with Python API documentation;
- generated release notes;
- the public Rust package verification job;
- one exact `SHA256SUMS` manifest reused by publication; and
- four clean-host reports produced from downloaded artifacts and installed
  paths.

The release workflow also packages a documentation archive. The checksum job
collects every artifact and creates one manifest over every release asset.
Publication jobs reuse that gate and wait for the clean-host rehearsal. They
are also guarded by `github.ref_type == 'tag'`, so pull requests and
branch-based manual runs cannot publish. Tag publication has one additional
fail-closed readiness gate described below.

## Clean-host rehearsal

The release workflow waits for every construction and wheel-test job, creates
one checksum manifest over those exact files, and then runs an installed
rehearsal on Linux x86-64, macOS Intel, macOS Apple silicon, and Windows
x86-64. Each runner extracts the downloaded native archive into a temporary
prefix. It does not run an application from `target/` or use a workspace
example as a fallback.

Every host checks the native archive, installed wheel, target-specific VSIX,
first-sound source, TUI version, nonzero offline render, exact project lock,
audio-profile ownership, and sandboxed Wasm component activation. Linux also
rebuilds the downloaded public `.crate` files as local path dependencies,
opens the extracted book and installed Python API, and runs a score emitted by
the installed CLI through the pinned Csound executable.

Each report retains exact artifact digests and an explicit blocked record for
the Ableton Extension. That acceptance remains blocked by ABL-003. A green
repository-ready rehearsal is not Ableton acceptance and is not release
signoff. Maintainers must not mark REL-007 complete until ABL-003 supplies the
licensed, distributable Extension and real acceptance evidence.

## Fail-closed release readiness

Every clean-host job binds its report to the exact release version, complete
workflow commit, and SHA-256 digest of the candidate `SHA256SUMS`. Binding does
not convert a repository-ready result into acceptance.

On a tag, the `release-readiness` job downloads all four bound reports and the
same checksum manifest. It also consumes the versioned records under
`release/readiness/evidence`. Publication requires:

- accepted reports from all four supported targets;
- `release_signoff: true` and no blocker in every report;
- exact artifact digests from the candidate checksum manifest; and
- approved, reviewed REL-007, OPS-001, GOV-001, and ACC-001 records for that
  exact version, uploaded from the workflow commit and byte-bound by the gate
  result to the commit and checksum-manifest digest.

The checked records intentionally say `not_ready`. This means artifact
construction and branch-based rehearsal remain available, while a tag cannot
publish. Follow [the release readiness contract](release/readiness/README.md)
before changing any record to `accepted`. Every publication job depends on the
single readiness job. Missing, malformed, stale, unknown, placeholder, or
tampered evidence fails closed.

## Prepare a tag

1. Make the tree clean and update all workspace, Python, and extension versions
   together.
2. Run the repository checks described in `CONTRIBUTING.md`.
3. Create a dated release-authorization record naming the release authority,
   exact commit and version, delegated permissions, disclosed conflicts, and
   the decision for every unresolved private security report. Do not include
   confidential report details in a public record.
4. Verify public crate packaging:

   ```console
   ./scripts/verify-public-packages.sh
   ```

5. Generate and inspect the proposed notes:

   ```console
   ./scripts/generate-release-notes.sh 0.1.0 /tmp/neume-release-notes.md HEAD
   ```

6. Open a pull request and wait for the release dry run and normal CI to pass.
7. Complete and review the four release-readiness records for the release
   version. Confirm each record hashes the reviewed external evidence and
   contains no placeholder or unresolved state.
8. Merge the exact commit that was tested.
9. Create and push the matching annotated tag:

   ```console
   git tag -a v0.1.0 -m "Neume v0.1.0"
   git push origin v0.1.0
   ```

Do not move a release tag. If construction fails, fix the cause in a new commit
and use a new prerelease version.

## Publication result

A successful tag run:

1. verifies tag, workspace, Python, and extension version identity;
2. builds and smoke-tests native applications;
3. builds stable ABI Python wheels;
4. packages and inspects the VS Code extension;
5. builds the book and installed Python API documentation;
6. creates a GitHub prerelease with every artifact and checksum;
7. publishes wheels through the trusted PyPI environment;
8. publishes foundational Rust crates in dependency order;
9. publishes the VSIX through the marketplace environment;
10. deploys documentation through the GitHub Pages environment.

The numbered list describes the complete result, not a global serialization
order. PyPI, Crates.io, Marketplace, and Pages jobs wait for their own tested
inputs and can run concurrently with GitHub Release publication. The Rust
publisher alone is serialized internally so dependency crates become visible
before their consumers are submitted.

GitHub Release archives are the canonical distribution for the CLI and TUI.
PyPI is canonical for Python users. The VS Code Marketplace is canonical for
editor users. Crates.io packages expose the foundational Rust contracts, not
the application binaries.

## Verify a published release

Use a clean machine for each supported platform:

```console
neume --version
neume-tui --version
python -c "import neume; print(neume.__doc__)"
```

Install the marketplace extension, open a `.neu` file, and confirm that its
language features start. Download the documentation site and confirm that the
book and Python API both load without external file references.

Compare every downloaded GitHub asset against `SHA256SUMS`. Individual native
and documentation archives also retain adjacent checksum files for users who
download only one artifact.

Verify all four extension targets, not only the host used for the final manual
check. The workflow has already extracted every VSIX and run its packaged
server version probe on the matching native runner.

## Failure handling

Treat a partially published run as a failed release:

- preserve logs and artifacts from the failed workflow;
- do not replace files attached to an existing tag;
- identify which external registry accepted an artifact;
- bump the prerelease version everywhere;
- rerun the pull-request construction path;
- publish a new tag.

This policy keeps each tag immutable and avoids hidden differences between a
tested artifact and a published artifact.
