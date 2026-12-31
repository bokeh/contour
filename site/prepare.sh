#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
sh tools/docs.sh
# Compile the package against the same kernel with the site's pinned TypeScript.
site/node_modules/.bin/tsc --project typescript
(cd typescript && node embed.mjs)
rm -rf site/public/api site/public/screenshots
mkdir -p site/public/api site/public/screenshots
cp -R target/interactive/doc/. site/public/api/
cp demos/screenshots/*.webp site/public/screenshots/
cp LICENSE.txt site/src/contour.svg site/public/
# Reuse the package documentation, replacing the heading with Starlight frontmatter.
guide_page() {
    printf '%s\n' '---' "title: $1" '---'
    # The TypeScript guide already opens with its own interactive example.
    sed -e '1d' -e '/<!-- package demos -->/,/<!-- end package demos -->/d' \
        -e 's|](https://contour\.bokeh\.org/|](../|g' "$2"
}
guide_page "WebAssembly interface" wasm/ABI.md > site/src/content/docs/abi.md
guide_page "TypeScript" typescript/README.md > site/src/content/docs/typescript.md
node site/releases.mjs

# Keep the overview and README on the same set of measured file sizes.
awk '/^## / { sizes = ($0 == "## Package sizes"); next } sizes' README.md > site/src/package-sizes.md
grep -q '^|' site/src/package-sizes.md
