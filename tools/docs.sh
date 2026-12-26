#!/bin/sh
set -eu
cd "$(dirname "$0")/.."

cargo build --locked --release --target wasm32-unknown-unknown --target-dir target
cargo build --locked --release -p contour-demo-mesher --target wasm32-unknown-unknown --target-dir target/mesher
cargo clean --doc --target-dir target/interactive
mkdir -p target/interactive
cat site/src/styles/palette.css site/rustdoc/theme.css > target/interactive/contour.css
{
    printf '<script>\n'
    cat site/rustdoc/header.mjs
    printf '\n</script>\n'
} > target/interactive/header.html
cargo rustdoc -p bokeh-contour --locked --lib --target-dir target/interactive -- \
    --extend-css target/interactive/contour.css \
    --html-in-header target/interactive/header.html \
    --html-before-content site/rustdoc/header.html
cp site/src/contour.svg target/interactive/doc/
# Rustdoc's shared help pages link to a crate index that Cargo does not emit.
printf '%s\n' '<!doctype html><html lang="en"><meta charset="utf-8"><title>Rust API</title><meta http-equiv="refresh" content="0;url=contour/"><a href="contour/">Bokeh Contour Rust API</a></html>' > target/interactive/doc/index.html

dir=target/interactive/doc/contour
cp target/wasm32-unknown-unknown/release/contour.wasm "$dir/"
cp target/mesher/wasm32-unknown-unknown/release/contour_demo_mesher.wasm "$dir/"
cp wasm/examples/wasm.mjs wasm/examples/wasm-browser.mjs "$dir/"
cat LICENSE.txt demos/mesher/THIRD_PARTY_LICENSES.txt > "$dir/demo-licenses.txt"
{
    cat demos/wasm.html
    printf '<!-- Demo licensing notices\n'
    cat "$dir/demo-licenses.txt"
    printf '\n-->\n'
    cargo run --locked --release --target-dir target -p contour-demo --no-default-features --example web
    printf '<script type="application/wasm" id="kernel">'
    base64 < "$dir/contour.wasm"
    printf '</script>\n'
    printf '<script type="application/wasm" id="mesher">'
    base64 < "$dir/contour_demo_mesher.wasm"
    printf '</script>\n'
} > "$dir/wasm.html"
echo "Open $dir/index.html for Rust reference or $dir/wasm.html for the browser demo"
