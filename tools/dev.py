"""Run tests, lint and documentation checks for the Rust workspace."""

import argparse

from . import workspace


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    check = commands.add_parser("check", help="Run workspace tests, lint and rustdoc")
    check.add_argument(
        "--quick",
        action="store_true",
        help="Skip Wasmtime, the desktop GUI and actionlint",
    )
    tests = commands.add_parser("test", help="Test Rust, WebAssembly and the examples")
    tests.add_argument("--no-desktop", action="store_true", help="Skip Contour Lab")
    commands.add_parser(
        "lint", help="Check formatting, generated files and code quality"
    )
    args = parser.parse_args()
    match args.command:
        case "check":
            workspace.check(quick=args.quick)
        case "test":
            workspace.tests(desktop=not args.no_desktop)
        case "lint":
            workspace.lint()


if __name__ == "__main__":
    workspace.run_cli(main)
