#!/usr/bin/env bash
set -euo pipefail

readonly version='3.14.1'
readonly archive_sha256='ee640c68777ae697682066ce5c4a8b7e56c5b223e76c79c13b5be5387ee55bb2'
readonly url="https://github.com/supercollider/supercollider/releases/download/Version-${version}/SuperCollider-${version}-Source.tar.bz2"
readonly work_root="${RUNNER_TEMP:?RUNNER_TEMP is required}/neume-supercollider-${version}"
readonly source_root="${work_root}/source"
readonly build_root="${work_root}/build"
archive="$(mktemp "${RUNNER_TEMP}/supercollider.XXXXXX.tar.bz2")"

sudo apt-get update
sudo apt-get install -y --no-install-recommends \
  build-essential \
  cmake \
  libasound2-dev \
  libfftw3-dev \
  libicu-dev \
  libjack-jackd2-dev \
  libncurses-dev \
  libreadline-dev \
  libsndfile1-dev \
  libudev-dev \
  ninja-build \
  pkg-config

curl -L --fail --silent --show-error --output "$archive" "$url"
echo "${archive_sha256}  ${archive}" | sha256sum --check --strict
mkdir -p "$source_root" "$build_root"
tar -xjf "$archive" --strip-components=1 -C "$source_root"

cmake -S "$source_root" -B "$build_root" -G Ninja \
  -DCMAKE_BUILD_TYPE=Release \
  -DENABLE_TESTSUITE=OFF \
  -DINSTALL_HELP=OFF \
  -DNO_AVAHI=ON \
  -DNO_X11=ON \
  -DSCLANG_SERVER=OFF \
  -DSC_ABLETON_LINK=OFF \
  -DSC_HIDAPI=OFF \
  -DSC_IDE=OFF \
  -DSC_QT=OFF \
  -DSUPERNOVA=OFF
cmake --build "$build_root" --target sclang --parallel 2

"${build_root}/lang/sclang" -v
echo "${build_root}/lang" >> "${GITHUB_PATH:?GITHUB_PATH is required}"
echo "NEUME_SCLANG_CONFIG=${build_root}/build_sclang.cfg" >> "${GITHUB_ENV:?GITHUB_ENV is required}"
