#!/bin/sh
set -eu
cd "$(dirname "$0")/.."

# Test and type-check the same installation path through the source distribution.
version=$1
dir=$2
shift 2
uv build python --python "$version" --out-dir "$dir"
uv venv --python "$version" "$dir/env"
uv pip install --python "$dir/env/bin/python" "$dir"/*.whl "$@"
