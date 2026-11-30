#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."

if [[ $# -ne 1 ]]; then
  echo "usage: $0 NEUME_CLI" >&2
  exit 2
fi

scratch="$(mktemp -d)"
trap 'rm -rf -- "$scratch"' EXIT
integrations=examples/integrations
python3 "$integrations/daw/prepare.py" --neume "$1" "$scratch/handoff"
schema_root=https://raw.githubusercontent.com/bitwig/dawproject/ee4dcdde75940f30e14e55401a26955a58b8322b
curl -fsSL --retry 3 "$schema_root/Project.xsd" -o "$scratch/Project.xsd"
curl -fsSL --retry 3 "$schema_root/MetaData.xsd" -o "$scratch/MetaData.xsd"
(
  cd "$scratch"
  shasum -a 256 --check <<'SCHEMAS'
58e2fd9864772850aac3eab1f3de8693857dc5384df6d29fbc320ae1de2347cc  Project.xsd
fb3ba378271770dddbcced8990aba537de3d36ff2d58573523460a699221c99f  MetaData.xsd
SCHEMAS
)
for score in cycle-flower yaman-in-teental; do
  archive="$scratch/handoff/$score/stems.dawproject"
  unzip -p "$archive" project.xml | xmllint --noout --schema "$scratch/Project.xsd" -
  unzip -p "$archive" metadata.xml | xmllint --noout --schema "$scratch/MetaData.xsd" -
done
