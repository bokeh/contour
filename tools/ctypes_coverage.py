"""Measure the Rust ctypes adapter through an installed wheel and Rust unit tests."""

import argparse
import json
import os
import shutil
import subprocess
import tempfile
from pathlib import Path

from .lcov import line_counts, write_summary
from .python import PYTEST, install
from .rust_coverage import llvm_tools
from .workspace import run_cli

SOURCE = Path("python/native/src/lib.rs")
REPORT = Path("target/coverage/ctypes")


def combine(wheel, unit):
    # Only the wheel defines the production lines. The unit binary also contains
    # tests in the same source file, and its LLVM function hashes can differ.
    shipped = line_counts(wheel, {SOURCE})[SOURCE]
    tests = line_counts(unit, {SOURCE})[SOURCE]
    if not any(shipped.values()) or not any(tests.get(n) for n in shipped):
        raise ValueError("Both test runs must exercise the ctypes adapter")
    return {n: hits + tests.get(n, 0) for n, hits in shipped.items()}


def profile(tmp, tools, name, binary, command):
    subprocess.run(
        command,
        env=dict(os.environ, LLVM_PROFILE_FILE=str(tmp / f"{name}-%m-%p.profraw")),
        check=True,
    )
    data = tmp / f"{name}.profdata"
    subprocess.run(
        (
            tools / "llvm-profdata",
            "merge",
            "-sparse",
            *tmp.glob(f"{name}-*.profraw"),
            "-o",
            data,
        ),
        check=True,
    )
    return subprocess.check_output(
        (
            tools / "llvm-cov",
            "export",
            binary,
            "-instr-profile",
            data,
            "-format=lcov",
            r"-include-filename-regex=^python[/\\]native[/\\]src[/\\]lib\.rs$",
        ),
        text=True,
    )


def measure(tmp):
    tools = llvm_tools()
    flags = "-C\x1finstrument-coverage"
    python = install(
        tmp,
        "3.14",
        "pytest",
        env=dict(
            os.environ,
            CARGO_ENCODED_RUSTFLAGS=flags,
            CARGO_PROFILE_RELEASE_STRIP="none",
        ),
    )
    pattern = "contour_ctypes.dll" if os.name == "nt" else "libcontour_ctypes.*"
    (library,) = (tmp / "env").rglob(pattern)
    wheel = profile(tmp, tools, "wheel", library, (python, *PYTEST))

    build = subprocess.check_output(
        (
            "cargo",
            "test",
            "--locked",
            "-p",
            "contour-ctypes",
            "--lib",
            "--no-run",
            "--message-format=json",
            "--target-dir",
            tmp / "unit",
        ),
        env=dict(
            os.environ,
            CARGO_ENCODED_RUSTFLAGS=f"{flags}\x1f--remap-path-prefix={Path.cwd()}=.",
        ),
        text=True,
    )
    (binary,) = (
        exe
        for line in build.splitlines()
        if (exe := json.loads(line).get("executable"))
    )
    unit = profile(tmp, tools, "unit", binary, (binary,))
    return combine(wheel, unit)


def main():
    REPORT.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=REPORT.resolve().parent) as tmp:
        counts = measure(Path(tmp))
    missed = [str(n) for n, hits in counts.items() if not hits]
    total = len(counts)
    hit = total - len(missed)
    with (REPORT / "lcov.info").open("w") as report:
        print(f"SF:{SOURCE}", file=report)
        for line, hits in counts.items():
            print(f"DA:{line},{hits}", file=report)
        print(f"LF:{total}\nLH:{hit}\nend_of_record", file=report)
    (REPORT / SOURCE.parent).mkdir(parents=True, exist_ok=True)
    shutil.copy(SOURCE, REPORT / SOURCE)
    shutil.copy("LICENSE.txt", REPORT)
    summary = (
        f"### Rust ctypes coverage\n\n`{SOURCE}` · {hit}/{total} lines ({hit / total:.2%})\n\n"
        f"Uncovered lines: {', '.join(missed) or 'none'}\n"
    )
    print(summary)
    write_summary(REPORT, summary)


if __name__ == "__main__":
    argparse.ArgumentParser(description=__doc__).parse_args()
    run_cli(main)
