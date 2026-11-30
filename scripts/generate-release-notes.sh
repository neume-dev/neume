#!/usr/bin/env bash
set -euo pipefail

usage() {
  echo "usage: $0 VERSION OUTPUT [REVISION]" >&2
  exit 2
}

[[ $# -ge 2 && $# -le 3 ]] || usage

version="${1#v}"
output="$2"
revision="${3:-HEAD}"
repository_root="$(CDPATH='' cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repository_root"

workspace_version="$(
  cargo metadata --no-deps --format-version 1 \
    | jq -r '
        .packages
        | map(.version)
        | unique
        | if length == 1 then .[0] else error("workspace packages have mixed versions") end
      '
)"

if [[ "$version" != "$workspace_version" ]]; then
  echo "release version $version does not match workspace version $workspace_version" >&2
  exit 1
fi

if ! git rev-parse --verify --quiet "${revision}^{commit}" >/dev/null; then
  echo "release revision does not resolve to a commit: $revision" >&2
  exit 1
fi

release_tag="v$version"
notes_path="release/notes/$release_tag.md"

if git rev-parse --verify --quiet "refs/tags/$release_tag" >/dev/null; then
  tagged_commit="$(git rev-list -n 1 "$release_tag")"
  revision_commit="$(git rev-parse "${revision}^{commit}")"
  if [[ "$tagged_commit" != "$revision_commit" ]]; then
    echo "$release_tag does not point at $revision" >&2
    exit 1
  fi
  previous_tag="$(git describe --tags --abbrev=0 "${release_tag}^" 2>/dev/null || true)"
else
  previous_tag="$(git describe --tags --abbrev=0 "$revision" 2>/dev/null || true)"
fi

if git cat-file -e "${revision}:$notes_path" 2>/dev/null; then
  mkdir -p "$(dirname -- "$output")"
  git show "${revision}:$notes_path" >"$output"
  exit 0
fi

if [[ -n "$previous_tag" ]]; then
  revision_range="$previous_tag..$revision"
else
  revision_range="$revision"
fi

temporary_dir="$(mktemp -d)"
trap 'rm -rf "$temporary_dir"' EXIT

breaking="$temporary_dir/breaking"
features="$temporary_dir/features"
fixes="$temporary_dir/fixes"
documentation="$temporary_dir/documentation"
other="$temporary_dir/other"
touch "$breaking" "$features" "$fixes" "$documentation" "$other"

while IFS=$'\t' read -r commit subject; do
  [[ -n "$commit" ]] || continue
  entry="- $subject (\`$commit\`)"
  case "$subject" in
    *"!: "*|*"!:") printf '%s\n' "$entry" >>"$breaking" ;;
    feat:*|feat\(*\):*) printf '%s\n' "$entry" >>"$features" ;;
    fix:*|fix\(*\):*) printf '%s\n' "$entry" >>"$fixes" ;;
    docs:*|docs\(*\):*) printf '%s\n' "$entry" >>"$documentation" ;;
    merge:*|Merge\ *) ;;
    *) printf '%s\n' "$entry" >>"$other" ;;
  esac
done < <(git log --reverse --format='%h%x09%s' "$revision_range")

mkdir -p "$(dirname -- "$output")"
{
  printf '# Neume %s\n\n' "$release_tag"
  printf '> Neume is prerelease software. Language, API, schema, and project '
  printf 'format changes remain intentionally unconstrained by compatibility.\n\n'
  if [[ -n "$previous_tag" ]]; then
    printf 'Changes since %s%s%s.\n' '`' "$previous_tag" '`'
  else
    printf 'Initial prerelease history through %s%s%s.\n' '`' "$release_tag" '`'
  fi

  for section in \
    "Breaking changes:$breaking" \
    "Features:$features" \
    "Fixes:$fixes" \
    "Documentation:$documentation" \
    "Other changes:$other"; do
    heading="${section%%:*}"
    file="${section#*:}"
    if [[ -s "$file" ]]; then
      printf '\n## %s\n\n' "$heading"
      cat "$file"
    fi
  done
} >"$output"

