"""Measure the Rust ctypes adapter through an installed wheel and Rust unit tests."""

import json
import os
import shutil
import subprocess
import tempfile
from pathlib import Path

SOURCE = Path("python/native/src/lib.rs")
REPORT = Path("target/coverage/ctypes")


def line_counts(lcov):
    sources = [Path(row[3:]) for row in lcov.splitlines() if row.startswith("SF:")]
    if sources != [SOURCE]:
        raise ValueError(f"Expected coverage only for {SOURCE}, got {sources}")
    counts = {}
    for row in lcov.splitlines():
        if row.startswith("DA:"):
            line, hits, *_ = row[3:].split(",")
            counts[int(line)] = int(hits)
    return counts


def combine(wheel, unit):
    # Only the wheel defines the production lines. The unit binary also contains
    # tests in the same source file, and its LLVM function hashes can differ.
    shipped = line_counts(wheel)
    tests = line_counts(unit)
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
            r"-include-filename-regex=^python/native/src/lib\.rs$",
        ),
        text=True,
    )


def measure(tmp):
    sysroot = subprocess.check_output(
        ("rustc", "--print", "sysroot"), text=True
    ).strip()
    host = subprocess.check_output(
        ("rustc", "--print", "host-tuple"), text=True
    ).strip()
    tools = Path(sysroot) / "lib/rustlib" / host / "bin"

    flags = "-C instrument-coverage"
    subprocess.run(
        ("sh", "tools/install-wheel.sh", "3.14", tmp, "pytest"),
        env=dict(os.environ, RUSTFLAGS=flags, CARGO_PROFILE_RELEASE_STRIP="none"),
        check=True,
    )
    (library,) = (tmp / "env").rglob("libcontour_ctypes.*")
    pytest = (tmp / "env/bin/python", "-m", "pytest", "-q", "python/tests")
    wheel = profile(tmp, tools, "wheel", library, pytest)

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
        env=dict(os.environ, RUSTFLAGS=f"{flags} --remap-path-prefix={Path.cwd()}=."),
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
    (REPORT / "summary.md").write_text(summary)
    if path := os.getenv("GITHUB_STEP_SUMMARY"):
        with Path(path).open("a") as output:
            output.write(summary)


if __name__ == "__main__":
    main()
