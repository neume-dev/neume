#!/usr/bin/env bash
set -euo pipefail

repository_root="$(CDPATH= cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
provider_manifest="$repository_root/providers/ableton-link/Cargo.toml"

root_metadata="$(cargo metadata \
  --locked \
  --format-version 1 \
  --manifest-path "$repository_root/Cargo.toml")"
if grep -q '"name":"rusty_link"' <<<"$root_metadata"; then
  echo "rusty_link entered the default MIT dependency graph" >&2
  exit 1
fi
if grep -q 'name = "rusty_link"' "$repository_root/Cargo.lock"; then
  echo "rusty_link entered the default MIT lockfile" >&2
  exit 1
fi

provider_metadata="$(cargo metadata \
  --locked \
  --format-version 1 \
  --manifest-path "$provider_manifest")"
if ! grep -q '"name":"rusty_link"' <<<"$provider_metadata"; then
  echo "the separate provider graph is missing rusty_link" >&2
  exit 1
fi
if ! grep -q 'providers/ableton-link/vendor/rusty-link' <<<"$provider_metadata"; then
  echo "the separate provider graph is not using its audited local rusty_link fork" >&2
  exit 1
fi
if ! grep -q '"license":"GPL-2.0-or-later"' <<<"$provider_metadata"; then
  echo "the separate provider graph does not disclose its GPL-2.0-or-later boundary" >&2
  exit 1
fi

echo "PASS: default MIT graph excludes rusty_link"
echo "PASS: separate provider graph uses the audited local GPL-2.0-or-later fork"
