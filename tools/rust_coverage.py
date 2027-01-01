"""Instrument the kernel tests with rustc's own LLVM tools."""

import argparse
import os
import re
import shutil
import subprocess
from pathlib import Path

from .lcov import line_counts, write_summary
from .workspace import run, run_cli

REPORT = Path("target/coverage")


def llvm_tools():
    sysroot = subprocess.check_output(
        ("rustc", "--print", "sysroot"), text=True
    ).strip()
    host = subprocess.check_output(
        ("rustc", "--print", "host-tuple"), text=True
    ).strip()
    return Path(sysroot) / "lib/rustlib" / host / "bin"


def generated_cases(log):
    rows = [
        (int(n), label)
        for n, label in re.findall(
            r"^(\d+) generated cases for (.+)$", log, flags=re.MULTILINE
        )
    ]
    if not rows:
        raise ValueError("Missing generated test counts")
    total = sum(n for n, _ in rows)
    return f"{total} generated cases across {len(rows)} tests\n" + "".join(
        f"{count:8}  {label}\n" for count, label in sorted(rows, reverse=True)
    )


def measure():
    REPORT.mkdir(parents=True, exist_ok=True)
    tools = llvm_tools()
    binary = REPORT / ("tests.exe" if os.name == "nt" else "tests")
    raw = REPORT / "kernel.profraw"
    data = REPORT / "kernel.profdata"
    run(
        "rustc",
        "--edition=2021",
        "--test",
        "-C",
        "instrument-coverage",
        f"--remap-path-prefix={Path.cwd()}=.",
        "rust/src/lib.rs",
        "-o",
        binary,
    )

    result = subprocess.run(
        (binary, "--show-output"),
        stdout=subprocess.PIPE,
        env=dict(os.environ, LLVM_PROFILE_FILE=str(raw)),
        encoding="utf-8",
        check=False,
    )
    (REPORT / "tests.log").write_text(result.stdout, encoding="utf-8")
    if result.returncode:
        print(result.stdout)
        result.check_returncode()
    for line in result.stdout.splitlines():
        if line.startswith(("running ", "test ")):
            print(line)

    run(tools / "llvm-profdata", "merge", "-sparse", raw, "-o", data)
    # Only production modules in rust/src, excluding nested tests and the sysroot.
    args = (
        binary,
        "-instr-profile",
        data,
        r"-include-filename-regex=^rust[/\\]src[/\\][^/\\]+[.]rs$",
    )
    cov = tools / "llvm-cov"
    report = subprocess.check_output((cov, "report", *args), text=True)
    summary = generated_cases(result.stdout) + "\n" + report
    (REPORT / "summary.txt").write_text(summary, encoding="utf-8")
    write_summary(REPORT, f"### Rust kernel coverage\n\n```text\n{summary}```\n")
    lcov = subprocess.check_output((cov, "export", *args, "-format=lcov"), text=True)
    line_counts(lcov, set(Path("rust/src").glob("*.rs")))
    (REPORT / "lcov.info").write_text(lcov, encoding="utf-8")
    with (REPORT / "index.html").open("wb") as stream:
        run(
            cov,
            "show",
            *args,
            "-format=html",
            "-show-line-counts-or-regions",
            stdout=stream,
        )
    shutil.copy("LICENSE.txt", REPORT)


if __name__ == "__main__":
    argparse.ArgumentParser(description=__doc__).parse_args()
    run_cli(measure)
