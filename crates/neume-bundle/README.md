# neume-bundle

`neume-bundle` moves a complete, lock-verified Neume project between
compatible hosts. It preserves the exact project specification, project lock,
`.neume-project` snapshot, source, local modules, components, profiles,
adapters, assets, takes, and optional stems.

The crate does not define project state. `neume-project` still owns the
declarative specification and lock, while `neume-live` still owns the mutable
performance snapshot. A bundle is only a deterministic checked envelope over
those documents and their locked bytes.

Proprietary plugins, physical devices, and native packages are never copied
into an archive. Their exact requirements are recorded so a receiving host can
report what is missing before publishing or playing the project.

Use the command line interface for normal work:

```console
neume project bundle pack piece.neume-spec.toml \
  --lock piece.neume-lock.json \
  --project piece.neume-project \
  --output piece.neume-bundle

neume project bundle inspect piece.neume-bundle
neume project bundle unpack piece.neume-bundle --destination ./piece-copy
```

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

This crate is prerelease. Its archive schema may change cleanly before the
first release.
