#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."

scratch="$(mktemp -d)"
trap 'rm -rf -- "$scratch"' EXIT
compiler="${CXX:-c++}"
integrations=examples/integrations

"$compiler" -std=c++14 -Wall -Wextra -Werror \
  "$integrations/arduino/tests/controller_wire.cpp" -o "$scratch/controller"
"$scratch/controller"
"$compiler" -std=c++14 -Wall -Wextra -Werror \
  "$integrations/daisy/tests/voice_bank.cpp" -o "$scratch/voice_bank"
"$scratch/voice_bank"

for score in cycle-flower yaman-in-teental; do
  python3 "$integrations/daisy/embed_score.py" \
    "$integrations/shared/fixtures/$score.json" "$scratch/prepared_score_data.h" \
    --approve-fixed-pitch
  "$compiler" -std=c++14 -Wall -Wextra -Werror \
    -Icrates/neume-sdk/include -I"$scratch" \
    "$integrations/daisy/tests/prepared_score.cpp" -o "$scratch/prepared_score"
  "$scratch/prepared_score"
done
