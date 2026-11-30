#!/usr/bin/env bash
set -euo pipefail

site_root=${1:?usage: bash scripts/stage-pages.sh SITE_ROOT}
repository=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)

# The caller builds the book into the same tree used by GitHub Pages.
test -s "$site_root/book/index.html"
cp "$repository/site/index.html" "$site_root/index.html"
cp "$repository/.github/brand/mark-dark.svg" "$site_root/neume.svg"
