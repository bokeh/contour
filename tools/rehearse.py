"""Verify local release artifacts without uploading or publishing anything."""

import argparse
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from . import workspace
from .distributions import release_version
from .python import check as check_wheel
from .workspace import npm, run


def rehearse():
    bundle = ("node", "tools/bundle.mjs")
    revision = subprocess.check_output((*bundle, "--check-source"), text=True).strip()
    Path("target").mkdir(exist_ok=True)
    dist = Path(tempfile.mkdtemp(dir=Path("target").resolve(), prefix="rehearsal-"))
    run("uvx", "pytest@9.2.0", "-q", "tools/tests")
    workspace.check()
    run("cargo", "package", "--locked", "-p", "bokeh-contour")
    npm(
        "test",
        "--prefix",
        "typescript",
        env=dict(os.environ, CONTOUR_DIST_DIR=str(dist)),
    )
    check_wheel("3.14", parity=True, types=True, dist=dist)
    npm("run", "build", "--prefix", "site")
    run(*bundle, revision)
    shutil.copy(
        Path("target/package") / f"bokeh-contour-{release_version()}.crate", dist
    )
    run(
        sys.executable,
        "-m",
        "tools.distributions",
        dist,
        "--local",
        "--wasm",
        "target/bundle/contour.wasm",
    )
    run(*bundle, "--check-source", revision)
    print("Local rehearsal passed. Host distributions and checksums:", dist)


if __name__ == "__main__":
    argparse.ArgumentParser(description=__doc__).parse_args()
    workspace.run_cli(rehearse)
