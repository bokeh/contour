"""Run Bokeh Contour developer commands from a source checkout."""

import argparse
import os
import subprocess

import bench
import documentation
import rehearse
import rust_coverage
import wheel_checks
import workspace


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("check", help="Run workspace tests, lint and rustdoc")
    tests = commands.add_parser("test", help="Test Rust, WebAssembly and the examples")
    tests.add_argument("--no-desktop", action="store_true", help="Skip Contour Lab")
    commands.add_parser(
        "lint", help="Check formatting, generated files and code quality"
    )
    wheel = commands.add_parser(
        "python", help="Build and test an installed Python wheel"
    )
    wheel.add_argument(
        "--version", default="3.14", help="Interpreter requested from uv"
    )
    wheel.add_argument("--types", action="store_true", help="Run the type checkers too")
    wheel.add_argument(
        "--parity", action="store_true", help="Compare with the built Wasm module"
    )
    wheel.add_argument(
        "--coverage", action="store_true", help="Measure Python API coverage"
    )
    types = commands.add_parser(
        "types", help="Check Python types with mypy, Pyright and ty"
    )
    types.add_argument(
        "--step", choices=wheel_checks.CHECKERS, help="Run a single CI step"
    )
    commands.add_parser("docs", help="Build rustdoc and the offline WebAssembly demo")
    commands.add_parser(
        "prepare-site", help="Generate the inputs for the documentation site"
    )
    benchmarks = commands.add_parser("bench", help="Compare Rust, Wasmtime and Node")
    benchmarks.add_argument("--native", action="store_true", help="Measure only Rust")
    commands.add_parser(
        "coverage", help="Measure Rust kernel coverage and report generated cases"
    )
    commands.add_parser(
        "release", help="Rehearse the release locally without publishing"
    )
    args = parser.parse_args()

    os.chdir(workspace.ROOT)
    os.environ.setdefault("RUSTDOCFLAGS", "-D warnings")
    match args.command:
        case "check":
            workspace.check()
        case "test":
            workspace.tests(desktop=not args.no_desktop)
        case "lint":
            workspace.lint()
        case "python":
            wheel_checks.check(
                args.version,
                parity=args.parity,
                measure=args.coverage,
                types=args.types,
                dist=os.getenv("CONTOUR_DIST_DIR"),
            )
        case "types":
            wheel_checks.types(args.step)
        case "docs":
            documentation.docs()
        case "prepare-site":
            documentation.prepare_site()
        case "bench":
            bench.benchmark(native=args.native)
        case "coverage":
            rust_coverage.measure()
        case "release":
            rehearse.rehearse()


if __name__ == "__main__":
    try:
        main()
    except subprocess.CalledProcessError as error:
        raise SystemExit(error.returncode) from None
