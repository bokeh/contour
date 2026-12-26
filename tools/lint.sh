#!/bin/sh
set -eu
cd "$(dirname "$0")/.."

cargo fmt --all --check
cargo run --locked -p contour-tools --bin errors -- --check
actionlint
shellcheck tools/*.sh site/prepare.sh
set -- -D warnings -D rust_2018_idioms -D clippy::undocumented_unsafe_blocks \
    -D clippy::cast_ptr_alignment -D clippy::ptr_as_ptr -D clippy::dbg_macro -D clippy::todo
cargo clippy --locked --workspace --release --all-features --all-targets -- "$@"
cargo clippy --locked --release --target wasm32-unknown-unknown \
    -p bokeh-contour -p contour-demo-mesher -- "$@"
npm run lint --prefix typescript
typescript/node_modules/.bin/oxlint --deny-warnings site/*.mjs site/rustdoc/*.mjs site/src tools/*.mjs demos/mesher/*.mjs wasm/examples/*.mjs benchmarks/*.mjs
