"""Build and exercise the native wheel in an isolated environment."""

import os
import shutil
import tempfile
from pathlib import Path

from lcov import line_counts, write_summary
from workspace import run

TYPING = Path(os.environ.get("RUNNER_TEMP", "target")) / "typing"
CHECKERS = ("setup", "mypy", "pyright", "ty")
PYTEST = ("-m", "pytest", "-q", "python/tests")


def interpreter(directory):
    return (
        directory / "env" / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
    )


def install(directory, version, *dependencies, env=None):
    artifacts = directory / "dist"
    run("uv", "build", "python", "--python", version, "--out-dir", artifacts, env=env)
    (wheel,) = artifacts.glob("*.whl")
    run("uv", "venv", "--python", version, directory / "env")
    python = interpreter(directory)
    run("uv", "pip", "install", "--python", python, wheel, *dependencies)
    return python


def check_types(python, steps=CHECKERS):
    # Pyright resolves the installed package with the interpreter on PATH.
    env = dict(
        os.environ,
        PATH=os.pathsep.join((str(python.absolute().parent), os.environ["PATH"])),
    )
    checks = {
        "mypy": (
            "mypy",
            "--strict",
            "--warn-unreachable",
            "--strict-equality-for-none",
            "--cache-dir",
            "target/mypy",
        ),
        "pyright": (
            "pyright",
            "--project",
            "python/pyproject.toml",
            "--pythonpath",
            python,
        ),
        "ty": ("ty", "check", "--error-on-warning", "--python", python),
    }
    for step in steps:
        if step == "setup":
            run(
                "uv",
                "pip",
                "install",
                "--python",
                python,
                "mypy==2.5.0",
                "pyright==1.1.414",
                "ty==1.5.0",
            )
            run(python, "python/typing/consumer.py")
            continue

        # Keep source discovery from hiding a missing py.typed in the wheel.
        command = (python, "-m", *checks[step])
        run(*command, "python/src", env=env)
        run(*command, "python/typing", "python/examples", env=env)
        if step == "pyright":
            run(*command, "--verifytypes", "bokeh_contour", env=env)


def types(step):
    # Individual CI steps reuse the same wheel. A local run gets a fresh environment.
    if step is None:
        with tempfile.TemporaryDirectory() as tmp:
            check_types(install(Path(tmp), "3.14"))
    else:
        if step == "setup":
            install(TYPING, "3.14")
        check_types(interpreter(TYPING), (step,))


def coverage(python, directory):
    run("uv", "pip", "install", "--python", python, "coverage==7.18.1")
    env = dict(
        os.environ,
        COVERAGE_FILE=str(directory / ".coverage"),
        COVERAGE_RCFILE=str(Path("python/pyproject.toml").absolute()),
    )

    def measure(*args, **kwargs):
        return run(python, "-m", "coverage", *args, env=env, **kwargs)

    measure("run", "--parallel-mode", "--source=bokeh_contour", *PYTEST)
    # Combine before deleting the wheel so the paths map back to the checkout.
    measure("combine")
    report = Path("target/coverage/python")
    package = Path("python/src/bokeh_contour")
    (report / package).mkdir(parents=True, exist_ok=True)
    lcov = report / "lcov.info"
    measure("lcov", "-o", lcov)
    files = line_counts(lcov.read_text(encoding="utf-8"), set(package.glob("*.py")))
    for file in files:
        shutil.copy(file, report / file)
    shutil.copy("LICENSE.txt", report)
    measure("html", "-d", report / "html")
    summary = (
        "### Python API coverage\n\n"
        + measure(
            "report",
            "--format=markdown",
            "--show-missing",
            "--precision=2",
            capture_output=True,
            text=True,
        ).stdout
    )
    write_summary(report, summary)


def check(version, *, parity=False, measure=False, types=False, dist=None):
    with tempfile.TemporaryDirectory() as tmp:
        directory = Path(tmp)
        python = install(directory, version, "pytest")
        for example in sorted(Path("python/examples").glob("*.py")):
            run(python, example)
        artifacts = directory / "dist"
        (source,) = artifacts.glob("*.tar.gz")
        run(python, "tools/verify_wheel.py", version, source)
        if measure:
            coverage(python, directory)
        else:
            run(python, *PYTEST)
        if parity:
            run(
                "uv",
                "pip",
                "install",
                "--python",
                python,
                "-r",
                "benchmarks/requirements-parity.txt",
            )
            run(python, "-m", "pytest", "-q", "benchmarks/parity.py")
        if types:
            check_types(python)
        if dist:
            (wheel,) = artifacts.glob("*.whl")
            shutil.copy(wheel, dist)
            shutil.copy(source, dist)
