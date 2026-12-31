#!/bin/sh
set -eu
cd "$(dirname "$0")/.."

version=${1:-3.14}
case ${2-} in
    ''|--parity|--coverage) ;;
    *) echo "Usage: $0 [python-version] [--parity|--coverage]" >&2; exit 2 ;;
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
assert Path(bokeh_contour.__file__).samefile(dist.locate_file("bokeh_contour/__init__.py"))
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

if [ "${2-}" = --coverage ]; then
    uv pip install --python "$python" coverage==7.18.1
    export COVERAGE_FILE="$PWD/$tmp/.coverage" COVERAGE_RCFILE="$PWD/python/pyproject.toml"
    # Combining applies the wheel-to-source mapping before the environment goes away.
    "$python" -m coverage run --parallel-mode --source=bokeh_contour -m pytest -q python/tests
    "$python" -m coverage combine
    report=target/coverage/python
    mkdir -p "$report/python/src/bokeh_contour"
    "$python" -m coverage lcov -o "$report/lcov.info"
    for file in python/src/bokeh_contour/*.py; do
        grep -Fxq "SF:$file" "$report/lcov.info"
        cp "$file" "$report/$file"
    done
    cp LICENSE.txt "$report/"
    "$python" -m coverage html -d "$report/html"
    {
        printf '### Python API coverage\n\n'
        "$python" -m coverage report --format=markdown --show-missing --precision=2
    } > "$report/summary.md"
    cat "$report/summary.md"
    if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
        cat "$report/summary.md" >> "$GITHUB_STEP_SUMMARY"
    fi
else
    "$python" -m pytest -q python/tests
fi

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
