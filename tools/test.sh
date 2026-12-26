#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
export RUSTDOCFLAGS="${RUSTDOCFLAGS:--D warnings}"

case "$*" in
    "") ;;
    --no-desktop) set -- --exclude contour-demo ;;
    *) echo "Usage: sh tools/test.sh [--no-desktop]" >&2; exit 2 ;;
esac

cargo test --locked
for example in quickstart recipes grid triangles saddle; do
    cargo run --locked --example "$example"
done

# The Wasmtime tests load the release module from this path.
cargo build --locked --release --target wasm32-unknown-unknown --no-default-features --target-dir target/no-abi
cargo build --locked --release --target wasm32-unknown-unknown --target-dir target
cargo build --locked --release -p contour-demo-mesher --target wasm32-unknown-unknown --target-dir target/mesher
node demos/mesher/check.mjs
node tools/check-wasm-exports.mjs
node wasm/examples/check-wasm.mjs
cargo test --locked --workspace --release --all-features "$@"
