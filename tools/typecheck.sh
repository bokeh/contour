#!/bin/sh
set -eu
cd "$(dirname "$0")/.."

python=$1
shift
if [ "$#" -eq 0 ]; then
    set -- setup mypy pyright ty
fi

# Pyright's --verifytypes resolves the package with the interpreter on PATH.
bin=$(cd "$(dirname "$python")" && pwd)
export PATH="$bin:$PATH"

# Keep the consumer checks separate so a source path cannot hide a missing py.typed.
check_types() {
    "$python" -m "$@" python/src
    "$python" -m "$@" python/typing python/examples
}

for step do
    case "$step" in
        setup)
            uv pip install --python "$python" mypy==2.5.0 pyright==1.1.414 ty==1.5.0
            "$python" python/typing/consumer.py
            ;;
        mypy) check_types mypy --strict --warn-unreachable --strict-equality-for-none --cache-dir target/mypy ;;
        pyright)
            check_types pyright --project python/pyproject.toml --pythonpath "$python"
            "$python" -m pyright --project python/pyproject.toml --pythonpath "$python" --verifytypes bokeh_contour
            ;;
        ty) check_types ty check --error-on-warning --python "$python" ;;
        *) echo "Unknown type-check step: $step" >&2; exit 2 ;;
    esac
done
