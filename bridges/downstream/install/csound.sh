#!/usr/bin/env bash
set -euo pipefail

readonly package_version='1:6.18.1+dfsg-1ubuntu4'

sudo apt-get update
sudo apt-get install -y --no-install-recommends "csound=${package_version}"

actual="$(dpkg-query -W -f='${Version}' csound)"
if [[ "$actual" != "$package_version" ]]; then
  echo "expected Csound package ${package_version}, got ${actual}" >&2
  exit 1
fi
