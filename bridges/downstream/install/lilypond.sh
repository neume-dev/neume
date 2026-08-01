#!/usr/bin/env bash
set -euo pipefail

readonly version='2.24.4'
readonly archive_sha256='53bc1df875ee56dabe56ae1f0b4550237e0c9acc837b60f0ef8c42fc35a68641'
readonly url="https://gitlab.com/lilypond/lilypond/-/releases/v${version}/downloads/lilypond-${version}-linux-x86_64.tar.gz"
readonly install_root="${RUNNER_TEMP:?RUNNER_TEMP is required}/neume-lilypond-${version}"
archive="$(mktemp "${RUNNER_TEMP}/lilypond.XXXXXX.tar.gz")"

curl -L --fail --silent --show-error --output "$archive" "$url"
echo "${archive_sha256}  ${archive}" | sha256sum --check --strict
mkdir -p "$install_root"
tar -xzf "$archive" --strip-components=1 -C "$install_root"

"${install_root}/bin/lilypond" --version
echo "${install_root}/bin" >> "${GITHUB_PATH:?GITHUB_PATH is required}"
