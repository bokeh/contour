"""Generate the README patch from a complete, verified release build."""

import gzip
import os
import re
import sys
from difflib import unified_diff
from pathlib import Path

from .distributions import check_names, release_version, require


def kib(size):
    return (size + 512) // 1024


def table(dist, wasm, version):
    wheels = check_names(dist, version)
    (pyodide,) = (name for name in wheels if "pyemscripten" in name)
    native = [kib((dist / name).stat().st_size) for name in wheels if name != pyodide]
    crate = dist / f"bokeh-contour-{version}.crate"
    npm = dist / f"bokeh-contour-{version}.tgz"
    module = wasm.read_bytes()
    compressed = gzip.compress(module, compresslevel=9, mtime=0)
    return f"""## Package sizes

| File | Approximate size |
| --- | ---: |
| Rust source archive (`bokeh-contour`) | {kib(crate.stat().st_size)} KiB |
| npm archive (`@bokeh/contour`, including WebAssembly) | {kib(npm.stat().st_size)} KiB |
| Native Python wheel (excluding NumPy) | {min(native)}\N{EN DASH}{max(native)} KiB |
| Pyodide wheel (excluding Pyodide and NumPy) | {kib((dist / pyodide).stat().st_size)} KiB |
| Standalone `contour.wasm` | {kib(len(module))} KiB raw, {kib(len(compressed))} KiB gzipped |

These sizes are for {version} builds. The native Python range covers {len(native)} wheels.
"""


def readme_table(text):
    matches = re.findall(
        r"^## Package sizes\n\n(?:\|.*\|\n)+\nThese sizes are for .*\n",
        text,
        flags=re.MULTILINE,
    )
    require(len(matches) == 1, "Expected one README package sizes table")
    return matches[0]


def readme_patch(text, sizes):
    updated = text.replace(readme_table(text), sizes, 1)
    return "".join(
        unified_diff(
            text.splitlines(keepends=True),
            updated.splitlines(keepends=True),
            fromfile="a/README.md",
            tofile="b/README.md",
        )
    )


if __name__ == "__main__":
    sizes = table(Path(sys.argv[1]), Path(sys.argv[2]), release_version())
    patch = readme_patch(Path("README.md").read_text(encoding="utf-8"), sizes)
    if summary := os.getenv("GITHUB_STEP_SUMMARY"):
        with Path(summary).open("a", encoding="utf-8") as out:
            print("\n" + sizes, file=out)
    sys.stdout.write(patch)
