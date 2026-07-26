#!/usr/bin/env bash
set -euo pipefail

repository_root="$(CDPATH= cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repository_root"

if [[ "${1:-}" == "--dry-run" ]]; then
  exec ./scripts/verify-public-packages.sh
fi
if [[ $# -ne 0 ]]; then
  echo "usage: $0 [--dry-run]" >&2
  exit 2
fi
if [[ -z "${CARGO_REGISTRY_TOKEN:-}" ]]; then
  echo "CARGO_REGISTRY_TOKEN is required for publication" >&2
  exit 1
fi

version="$(
  cargo metadata --no-deps --format-version 1 \
    | jq -r '
        .packages
        | map(.version)
        | unique
        | if length == 1 then .[0] else error("workspace packages have mixed versions") end
      '
)"

is_published() {
  local crate="$1"
  curl \
    --silent \
    --show-error \
    --fail \
    "https://crates.io/api/v1/crates/$crate/$version" \
    >/dev/null 2>&1
}

publish_one() {
  local crate="$1"
  local attempt

  if is_published "$crate"; then
    echo "$crate $version is already visible on crates.io"
    return
  fi

  for attempt in $(seq 1 18); do
    echo "publishing $crate $version, attempt $attempt of 18"
    if cargo publish --locked -p "$crate"; then
      return
    fi
    if is_published "$crate"; then
      echo "$crate $version became visible after the publish response"
      return
    fi
    if [[ "$attempt" -lt 18 ]]; then
      sleep 10
    fi
  done

  echo "failed to publish $crate $version" >&2
  exit 1
}

for crate in \
  neume-core \
  neume-cat \
  neume-hierarchy \
  neume-bus \
  neume-package; do
  publish_one "$crate"
  for attempt in $(seq 1 18); do
    is_published "$crate" && break
    if [[ "$attempt" -eq 18 ]]; then
      echo "$crate $version did not become visible on crates.io" >&2
      exit 1
    fi
    sleep 10
  done
done
