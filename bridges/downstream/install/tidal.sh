#!/usr/bin/env bash
set -euo pipefail

readonly tidal_version='1.10.1'
readonly index_state='2025-07-12T00:00:00Z'
readonly package_environment='downstream-bridges'

cabal update
cabal install \
  --lib "tidal-${tidal_version}" \
  --index-state="$index_state" \
  --package-env="$package_environment"

installed_version=$(ghc -ignore-dot-ghci -package-env "$package_environment" \
  -e 'putStrLn (Data.Version.showVersion Paths_tidal.version)')
if [[ "$installed_version" != "$tidal_version" ]]; then
  printf 'Expected Tidal %s, found %s\n' "$tidal_version" "$installed_version" >&2
  exit 1
fi
printf 'Tidal %s\n' "$installed_version"
