#!/usr/bin/env bash
set -euo pipefail

repository_root="$(CDPATH= cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
provider_root="$repository_root/providers/ableton-link"
manifest="$provider_root/Cargo.toml"
operation="${1:-check}"

case "$operation" in
  check)
    cargo check --locked --manifest-path "$manifest" --all-targets
    ;;
  test)
    cargo test --locked --manifest-path "$manifest"
    ;;
  clippy)
    cargo clippy --locked --manifest-path "$manifest" --all-targets -- -D warnings
    ;;
  smoke)
    cargo run --locked --release --manifest-path "$manifest" -- \
      two-peer "${2:-137}" "${3:-4}" "${4:-15}"
    ;;
  audio-smoke)
    cargo run --locked --release --manifest-path "$manifest" -- \
      audio-localhost "${2:-15}"
    ;;
  install)
    install_root="${2:-$provider_root/install}"
    cargo install \
      --locked \
      --path "$provider_root" \
      --root "$install_root"
    printf 'installed %s/bin/neume-ableton-link-provider\n' "$install_root"
    ;;
  boundary)
    "$repository_root/scripts/verify-ableton-link-boundary.sh"
    ;;
  *)
    echo "usage: $0 {check|test|clippy|smoke [BPM QUANTUM TIMEOUT]|audio-smoke [TIMEOUT]|install [PREFIX]|boundary}" >&2
    exit 2
    ;;
esac
