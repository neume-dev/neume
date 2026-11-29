#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
root=$PWD
fixtures=$root/examples/integrations/shared/fixtures
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

cargo run --locked -p neume-sdk --features fixtures --example integration_fixtures -- --check
cargo build --locked -p neume-sdk --lib
libdir=${CARGO_TARGET_DIR:-target}/debug
case "$(uname -s)" in
    Darwin) set -- -framework Security ;;
    Linux) set -- -ldl -lpthread -lm ;;
    *) printf '%s\n' 'The C smoke helper expects macOS or Linux.' >&2; exit 1 ;;
esac
${CC:-cc} -std=c11 -Wall -Wextra -Werror -pedantic \
    -I crates/neume-sdk/include examples/integrations/shared/c_smoke.c \
    "$libdir/libneume_sdk.a" "$@" -o "$scratch/c_smoke"
for rate in 44100 48000; do
    for score in cycle-flower yaman-in-teental; do
        "$scratch/c_smoke" "$fixtures/$score-$rate.neub" "$fixtures/$score-$rate.tracks" "$rate"
    done
    tuned=$fixtures/yaman-in-teental-$rate-tuned
    "$scratch/c_smoke" "$tuned.neub" "$tuned.tracks" "$rate" sruti_22
done
