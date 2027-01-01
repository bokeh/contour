"""Build and check the Rust workspace and its WebAssembly consumers."""

import os
import shutil
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
WASM = "wasm32-unknown-unknown"
WASM_RELEASE = Path(WASM) / "release"


def run_cli(main, **kwargs):
    os.chdir(ROOT)
    os.environ.setdefault("RUSTDOCFLAGS", "-D warnings")
    try:
        main(**kwargs)
    except subprocess.CalledProcessError as error:
        raise SystemExit(error.returncode) from None


def run(*args, **kwargs):
    return subprocess.run(args, check=True, **kwargs)


def npm(*args, **kwargs):
    # Resolve npm.cmd on Windows without running the other commands in a shell.
    executable = shutil.which("npm.cmd" if os.name == "nt" else "npm")
    if not executable:
        raise FileNotFoundError("Install Node.js and npm")
    run(executable, *args, **kwargs)


def build_wasm(directory="target", *options):
    run(
        "cargo",
        "build",
        "--locked",
        "--release",
        "--target",
        WASM,
        "--target-dir",
        directory,
        *options,
    )


def demo_modules():
    build_wasm()
    build_wasm("target/mesher", "-p", "contour-demo-mesher")


def workspace_features(quick):
    # Both tests and Clippy would otherwise build Wasmtime and the desktop GUI.
    return "--no-default-features" if quick else "--all-features"


def tests(*, desktop=True, quick=False):
    run("cargo", "test", "--locked")
    for example in ("quickstart", "recipes", "grid", "triangles", "saddle"):
        run("cargo", "run", "--locked", "--example", example)

    build_wasm("target/no-abi", "--no-default-features")
    demo_modules()
    for script in (
        "demos/mesher/check.mjs",
        "tools/check-wasm-exports.mjs",
        "wasm/examples/check-wasm.mjs",
    ):
        run("node", script)
    exclude = () if desktop else ("--exclude", "contour-demo")
    run(
        "cargo",
        "test",
        "--locked",
        "--workspace",
        "--release",
        workspace_features(quick),
        *exclude,
    )


def lint(*, quick=False):
    run("cargo", "fmt", "--all", "--check")
    run(
        "cargo",
        "run",
        "--locked",
        "-p",
        "contour-tools",
        "--bin",
        "errors",
        "--",
        "--check",
    )
    if not quick:
        run("actionlint")
    flags = (
        "--",
        "-Dwarnings",
        "-Drust_2018_idioms",
        "-Dclippy::undocumented_unsafe_blocks",
        "-Dclippy::cast_ptr_alignment",
        "-Dclippy::ptr_as_ptr",
        "-Dclippy::dbg_macro",
        "-Dclippy::todo",
    )
    clippy = ("cargo", "clippy", "--locked", "--release")
    run(*clippy, "--workspace", workspace_features(quick), "--all-targets", *flags)
    run(
        *clippy,
        "--target",
        WASM,
        "-p",
        "bokeh-contour",
        "-p",
        "contour-demo-mesher",
        *flags,
    )
    npm("run", "lint", "--prefix", "typescript")
    run(
        "node",
        "typescript/node_modules/oxlint/bin/oxlint",
        "--deny-warnings",
        "site/*.mjs",
        "site/rustdoc/*.mjs",
        "site/src",
        "tools/*.mjs",
        "demos/mesher/*.mjs",
        "wasm/examples/*.mjs",
        "benchmarks/*.mjs",
    )


def check(*, quick=False):
    tests(quick=quick)
    lint(quick=quick)
    run("cargo", "doc", "--locked", "--no-deps")
