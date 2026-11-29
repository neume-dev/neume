#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 1 ]]; then
  echo "usage: $0 OUTPUT_DIRECTORY" >&2
  exit 2
fi

source_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
mkdir -p -- "$1"
output_dir="$(cd -- "$1" && pwd)"
arduino="${ARDUINO_CLI:-arduino-cli}"
version="$("$arduino" version)"
if [[ "$version" != *"Version: 1.6.0 "* ]]; then
  echo "Use Arduino CLI 1.6.0. Found $version" >&2
  exit 2
fi

export ARDUINO_DIRECTORIES_DATA="$output_dir/data"
export ARDUINO_DIRECTORIES_DOWNLOADS="$output_dir/downloads"
export ARDUINO_DIRECTORIES_USER="$output_dir/user"

"$arduino" core update-index
"$arduino" core install arduino:avr@1.8.7 arduino:renesas_uno@1.6.0
"$arduino" lib install MIDIUSB@1.0.5
"$arduino" compile --fqbn arduino:avr:leonardo \
  --build-path "$output_dir/leonardo" "$source_dir/LeonardoController"
"$arduino" compile --fqbn arduino:renesas_uno:minima \
  --build-path "$output_dir/minima" "$source_dir/MinimaController"
