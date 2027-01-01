"""Exercise the developer commands without building the workspace."""

import subprocess
import sys
from pathlib import Path

import bench
import pytest
import workspace
from rust_coverage import generated_cases


def test_commands_run_outside_the_repository(tmp_path):
    script = workspace.ROOT / "tools/dev.py"
    result = subprocess.run(
        (sys.executable, script, "--help"),
        cwd=tmp_path,
        check=True,
        capture_output=True,
        encoding="utf-8",
    )
    assert "check" in result.stdout and "release" in result.stdout
    assert not tuple(tmp_path.iterdir())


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
