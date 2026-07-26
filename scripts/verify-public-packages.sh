#!/usr/bin/env bash
set -euo pipefail

repository_root="$(CDPATH= cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repository_root"

expected_public="$(printf '%s\n' \
  neume-bus \
  neume-cat \
  neume-core \
  neume-hierarchy \
  neume-package)"
metadata="$(cargo metadata --no-deps --format-version 1)"
actual_public="$(
  jq -r '.packages[] | select(.publish != []) | .name' <<<"$metadata" \
    | sort
)"

if [[ "$actual_public" != "$expected_public" ]]; then
  echo "public crate inventory does not match the release contract" >&2
  echo "expected:" >&2
  echo "$expected_public" >&2
  echo "actual:" >&2
  echo "$actual_public" >&2
  exit 1
fi

version="$(
  jq -r '
    .packages
    | map(.version)
    | unique
    | if length == 1 then .[0] else error("public packages have mixed versions") end
  ' <<<"$metadata"
)"
package_dir="$repository_root/target/package"
package_args=()
if [[ "${NEUME_PACKAGE_ALLOW_DIRTY:-0}" == "1" ]]; then
  package_args+=(--allow-dirty)
fi

cargo package -p neume-core "${package_args[@]}"

core_patch="patch.crates-io.neume-core.path=\"$package_dir/neume-core-$version\""
cargo --config "$core_patch" package -p neume-cat "${package_args[@]}"

cat_patch="patch.crates-io.neume-cat.path=\"$package_dir/neume-cat-$version\""
for crate in neume-hierarchy neume-bus neume-package; do
  cargo \
    --config "$core_patch" \
    --config "$cat_patch" \
    package -p "$crate" "${package_args[@]}"
done
