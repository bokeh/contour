"""Run Bokeh Contour developer commands from a source checkout."""

import argparse
import os
import subprocess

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


if __name__ == "__main__":
    try:
        main()
    except subprocess.CalledProcessError as error:
        raise SystemExit(error.returncode) from None
