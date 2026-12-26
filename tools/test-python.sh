#!/bin/sh
set -eu
cd "$(dirname "$0")/.."

version=${1:-3.14}
case ${2-} in
    ''|--parity) ;;
    *) echo "Usage: $0 [python-version] [--parity]" >&2; exit 2 ;;
esac
mkdir -p target/python
tmp=$(mktemp -d target/python/test.XXXXXX)
trap 'rm -rf "$tmp"' EXIT
sh tools/install-wheel.sh "$version" "$tmp" pytest
python="$tmp/env/bin/python"

for example in python/examples/*.py; do
    "$python" "$example"
done
"$python" - "$version" "$tmp"/*.tar.gz <<'PY'
import json
import sys
import tarfile
import tomllib
from importlib.metadata import distribution
from importlib.util import find_spec
from pathlib import Path

import bokeh_contour

assert find_spec("wasmtime") is None
if sys.argv[1].endswith("t"):
    assert not sys._is_gil_enabled()

dist = distribution("bokeh-contour")
assert dist.locate_file("bokeh_contour/py.typed").is_file()
assert "wasm" not in (dist.metadata.get_all("Provides-Extra") or ())
assert not any("wasmtime" in req.lower() for req in dist.requires or ())
with tarfile.open(sys.argv[2]) as source:
    for path in (*source.getnames(), *dist.files):
        assert not str(path).endswith((".wasm", "bokeh_contour/wasm.py")), path

release = dist.version
for crate in ("rust", "python/native"):
    assert tomllib.loads(Path(crate, "Cargo.toml").read_text())["package"]["version"] == release
assert json.loads(Path("typescript/package.json").read_text())["version"] == release
for package in ("rust", "python"):
    assert Path(package, "LICENSE.txt").read_bytes() == Path("LICENSE.txt").read_bytes()
PY

"$python" -m pytest -q python/tests
if [ "${2-}" = --parity ]; then
    uv pip install --python "$python" -r benchmarks/requirements-parity.txt
    "$python" -m pytest -q benchmarks/parity.py
fi

if [ "${CONTOUR_CHECK_TYPES:-}" = 1 ]; then
    sh tools/typecheck.sh "$python"
fi

if [ -n "${CONTOUR_DIST_DIR:-}" ]; then
    cp "$tmp"/*.whl "$tmp"/*.tar.gz "$CONTOUR_DIST_DIR/"
fi
