"""Run these checks with the interpreter that has the wheel installed."""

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
assert Path(bokeh_contour.__file__).samefile(
    dist.locate_file("bokeh_contour/__init__.py")
)
assert dist.locate_file("bokeh_contour/py.typed").is_file()
assert "wasm" not in (dist.metadata.get_all("Provides-Extra") or ())
assert not any("wasmtime" in req.lower() for req in dist.requires or ())
with tarfile.open(sys.argv[2]) as source:
    for path in (*source.getnames(), *dist.files):
        assert not Path(path).as_posix().endswith((".wasm", "bokeh_contour/wasm.py")), (
            path
        )

release = dist.version
for crate in ("rust", "python/native"):
    assert (
        tomllib.loads(Path(crate, "Cargo.toml").read_text(encoding="utf-8"))["package"][
            "version"
        ]
        == release
    )
assert (
    json.loads(Path("typescript/package.json").read_text(encoding="utf-8"))["version"]
    == release
)
for package in ("rust", "python"):
    assert Path(package, "LICENSE.txt").read_bytes() == Path("LICENSE.txt").read_bytes()
