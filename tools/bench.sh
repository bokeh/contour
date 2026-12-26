#!/bin/sh
set -eu
cd "$(dirname "$0")/.."

case "$*" in
    "") node --version >&2 ;;
    --native) ;;
    *) echo "Usage: sh tools/bench.sh [--native]" >&2; exit 2 ;;
esac

run_tool() {
    cargo run --locked --release -p contour-tools "$@"
}

# Keep fixture generation and compilation outside the timed loops.
run_tool --bin prepare >&2
cargo bench --locked --bench phase > target/native.csv
if [ "$#" -eq 0 ]; then
    cargo build --locked --release --target wasm32-unknown-unknown --target-dir target
    run_tool --features wasmtime --bin wasmtime > target/wasmtime.csv
    node benchmarks/wasm.mjs > target/node.csv
    set -- target/native.csv target/wasmtime.csv target/node.csv
else
    set -- target/native.csv
fi
run_tool --bin report -- "$@" > target/medians.csv
cat target/medians.csv
cargo bench --locked --bench topology > target/topology.csv
cat target/topology.csv
