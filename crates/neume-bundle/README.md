# neume-bundle

`neume-bundle` packages a complete, lock-verified Neume project for transfer
between compatible hosts.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate to preserve the exact project specification, project lock,
`.neume-project` snapshot, source, local modules, components, profiles,
adapters, assets, takes, and optional stems in one deterministic checked
envelope.

## Highlights

- Canonical portable paths and SHA-256 digests for every ordinary file.
- Bounded streaming pack, inspect, verify, and unpack operations.
- Exact owner-document preservation without a translated project schema.
- Explicit external plugin, device, and native-package requirements.
- Staged validation followed by one final publication rename.

## Use

Use the command line interface for normal work:

```console
neume project bundle pack piece.neume-spec.toml \
  --lock piece.neume-lock.json \
  --project piece.neume-project \
  --output piece.neume-bundle

neume project bundle inspect piece.neume-bundle
neume project bundle unpack piece.neume-bundle --destination ./piece-copy
```

## Boundaries

The crate does not define project state. `neume-project` still owns the
declarative specification and lock, while `neume-live` still owns the mutable
performance snapshot. A bundle is only a deterministic checked envelope over
those documents and their locked bytes.

Proprietary plugins, physical devices, and native packages are never copied
into an archive. Their exact requirements are recorded so a receiving host can
report what is missing before publishing or playing the project.

The archive format is intentionally small and deterministic. Every path is a
portable safe descendant, every ordinary file has a SHA-256 digest, directory
entries preserve empty directories, and the canonical manifest is covered by
its own digest. Packing verifies the owner lock before and after walking the
tree, then rehashes every file while streaming it into a temporary archive.
Inspection and unpacking enforce finite entry, per-file, total-payload, owner
document, and manifest limits before streaming payloads through bounded
buffers. Unpacking completes validation before it creates a staging directory,
then publishes that directory with one rename. A destination found during
preflight is rejected. Concurrent writers sharing the destination parent must
coordinate publication themselves.

## Documentation

See the [portable bundle reference](../../book/src/reference/project-bundles.md)
and the [crate map](../../book/src/reference/crate-map.md).
