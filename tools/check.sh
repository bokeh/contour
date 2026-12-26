#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
export RUSTDOCFLAGS="${RUSTDOCFLAGS:--D warnings}"

sh tools/test.sh
sh tools/lint.sh
cargo doc --locked --no-deps
