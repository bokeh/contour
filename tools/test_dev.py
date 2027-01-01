"""Exercise the developer commands without building the workspace."""

import subprocess
import sys
from pathlib import Path

import pytest

from . import bench, workspace
from .rust_coverage import generated_cases


@pytest.mark.parametrize(
    ("module", "option"),
    (
        ("dev", "check"),
        ("python", "types"),
        ("docs", "--site"),
        ("bench", "--native"),
        ("rust_coverage", "kernel"),
        ("ctypes_coverage", "ctypes"),
        ("rehearse", "release"),
    ),
)
def test_module_help(module, option):
    result = subprocess.run(
        (sys.executable, "-m", f"tools.{module}", "--help"),
        cwd=workspace.ROOT,
        check=True,
        capture_output=True,
        encoding="utf-8",
    )
    assert option in result.stdout


def test_workspace_failure_stops_before_lint(monkeypatch):
    calls = []

    def fail(*args):
        calls.append(args)
        raise subprocess.CalledProcessError(42, args)

    monkeypatch.setattr(workspace, "run", fail)
    with pytest.raises(subprocess.CalledProcessError):
        workspace.check()
    assert calls == [("cargo", "test", "--locked")]


def test_generated_case_report():
    log = "running 3 tests\n2 generated cases for grids\ntest other ... ok\n10 generated cases for meshes\n"
    assert generated_cases(log) == (
        "12 generated cases across 2 tests\n      10  meshes\n       2  grids\n"
    )
    with pytest.raises(ValueError, match="Missing generated"):
        generated_cases("test result: ok")


def test_native_benchmarks_skip_webassembly(tmp_path, monkeypatch):
    monkeypatch.chdir(tmp_path)
    (tmp_path / "target").mkdir()
    calls = []

    def record(*args, **kwargs):
        calls.append(args)

    monkeypatch.setattr(bench, "run", record)
    monkeypatch.setattr(
        bench, "build_wasm", lambda: pytest.fail("unexpected Wasm build")
    )
    bench.benchmark(native=True)
    assert all(command[0] == "cargo" for command in calls)
    assert [command[-1] for command in calls] == [
        "prepare",
        "phase",
        Path("target/native.csv"),
        "topology",
    ]
