#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")"
if [[ -n ${DOCKER_BIN:-} ]]; then
  docker=$DOCKER_BIN
elif command -v docker > /dev/null 2>&1; then
  docker=docker
elif [[ -x /Applications/Docker.app/Contents/Resources/bin/docker ]]; then
  docker=/Applications/Docker.app/Contents/Resources/bin/docker
  export PATH="${docker%/*}:$PATH"
else
  echo 'Docker is required for the PDS rehearsal.' >&2
  exit 1
fi

"$docker" info --format '{{.ServerVersion}}' > /dev/null
image=$("$docker" build --quiet --file Dockerfile .)
container=$("$docker" run --detach --init --cap-drop=ALL --publish 127.0.0.1::2583 "$image")
trap '"$docker" rm --force "$container" > /dev/null' EXIT
binding=$("$docker" port "$container" 2583/tcp)
export NEUME_TEST_PDS_URL="http://$binding"

for _ in {1..45}; do
  if curl --silent --fail --max-time 1 "$NEUME_TEST_PDS_URL/xrpc/com.atproto.server.describeServer" > /dev/null; then
    npm run test:pds
    exit 0
  fi
  if [[ $("$docker" inspect --format '{{.State.Running}}' "$container") != true ]]; then
    break
  fi
  sleep 1
done

"$docker" logs "$container" >&2
echo 'The local PDS failed to start.' >&2
exit 1
