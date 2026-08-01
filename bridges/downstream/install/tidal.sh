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

ghc-pkg --package-env "$package_environment" field tidal version --simple-output
echo "NEUME_TIDAL_PACKAGE_ENV=${package_environment}" >> "${GITHUB_ENV:?GITHUB_ENV is required}"
