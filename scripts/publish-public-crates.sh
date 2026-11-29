#!/usr/bin/env bash
set -euo pipefail

repository_root="$(CDPATH= cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
if [[ $# -eq 1 && "$1" == --dry-run ]]; then
  exec "$repository_root/scripts/verify-public-packages.sh"
fi
exec python3 "$repository_root/scripts/crate-release.py" upload "$@"
