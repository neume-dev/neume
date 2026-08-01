# Downstream bridge runners

This directory owns the optional execution evidence for Neume's Tidal,
SuperCollider, Csound, and LilyPond language bridges.

> **Status:** These profiles are scheduled and manually dispatched checks.
> They are not part of normal library, command line, or audio builds.

## Purpose

The bridge registry distinguishes grammar shape, exact source bytes,
capability-indexed route laws, retained complement and losses, downstream
parse, and downstream execution. These runners test the last two layers with
independent programs at exact versions. A successful scheduled run publishes
supplemental evidence. It never edits the registry's revision 8
`EvidenceManifest` and never upgrades its grammar, source, or route-law claims.

## Pinned profiles

| Profile | Independent runner | Checked behavior |
|---|---|---|
| `tidal-1.10.1-ghci-v1` | Tidal `1.10.1`, GHC `9.8.2` | Evaluate emitted Tidal statements in GHCi and reject malformed Haskell |
| `supercollider-3.14.1-sclang-v1` | `sclang` `3.14.1` | Compile and evaluate emitted pattern code and reject malformed source |
| `csound-6.18.1-render-v1` | Ubuntu Csound `1:6.18.1+dfsg-1ubuntu4` | Parse, render, analyze a golden WAV, and reject an invalid orchestra |
| `lilypond-2.24.4-engrave-v1` | LilyPond `2.24.4` | Parse and engrave emitted notation and reject malformed notation |

LilyPond `2.24.4` is a deliberately pinned compatibility profile, not a claim
that it is the latest LilyPond release. The profile matches Neume's emitted
`\version "2.24.0"` family and uses the checksummed official `2.24.4` binary.

The SuperCollider and LilyPond installers verify upstream release SHA-256
digests. The Csound installer requests an exact Ubuntu package version. The
Tidal installer requests exact Tidal, GHC, Cabal, and Hackage index versions.
Every runner also probes the installed executable before accepting a result.

## Run without external tools

Validate the repository contract and record that no local execution occurred:

```sh
python3 bridges/downstream/run.py validate
python3 bridges/downstream/run.py record-not-run \
  --output /tmp/neume-downstream-not-run.json
cargo test -p neume-foreign --test downstream_profiles
```

`validate` checks revision 8, the exact seven-capability route set for every
bridge, profile identities, fixture digests, the Csound golden contract, and
the checked local not-run artifact. It does not search for or invoke downstream
programs.

## Run one installed profile

After installing the exact tool declared in `profiles.json`:

```sh
python3 bridges/downstream/run.py run \
  --profile csound-6.18.1-render-v1 \
  --output-dir /tmp/neume-csound-evidence
```

The runner first asks the Rust corpus helper to regenerate the representative
source and current evidence manifest. It refuses fixture drift, a manifest
revision other than 8, a changed executable version, an accepted negative
fixture, or an incomplete golden check.

## Scheduled workflow

The `downstream-bridges.yml` workflow runs monthly and supports manual dispatch
for one profile or all profiles. Each job provisions only its own optional
tool, runs the representative and known-invalid fixtures, and uploads logs,
rendered artifacts, the exact current manifest snapshot, and supplemental
downstream evidence.

The workflow is intentionally absent from pull request and push triggers. It
cannot add Tidal, SuperCollider, Csound, or LilyPond to the normal Rust or audio
dependency graph.

## Evidence boundary

Each published `evidence.json` contains revision 8, exact runner and artifact
identity, `DownstreamEvidence` shaped positive and negative results, and a copy
of the canonical bridge record used for the run. The field
`canonical_manifest_updated` is always `false`. Repository tests also require
the built-in registry claims to remain `not_run` until a separate reviewed
policy explicitly changes them.

The checked `evidence/local-not-run.json` records the state of the authoring
machine for this change. None of the four external tools was installed, so it
contains only honest `not_run` results.
