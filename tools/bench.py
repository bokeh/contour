"""Measure the same fixtures in Rust, Wasmtime and Node."""

import argparse
import sys
from pathlib import Path

from .workspace import build_wasm, run, run_cli


def csv(name, *command):
    output = Path("target") / f"{name}.csv"
    with output.open("wb") as stream:
        run(*command, stdout=stream)
    return output


def benchmark(*, native):
    tools = ("cargo", "run", "--locked", "--release", "-p", "contour-tools")
    bench = ("cargo", "bench", "--locked", "--bench")
    if not native:
        run("node", "--version", stdout=sys.stderr)
    # Keep fixture generation and compilation outside the timed loops.
    run(*tools, "--bin", "prepare", stdout=sys.stderr)
    samples = [csv("native", *bench, "phase")]
    if not native:
        build_wasm()
        samples.append(
            csv("wasmtime", *tools, "--features", "wasmtime", "--bin", "wasmtime")
        )
        samples.append(csv("node", "node", "benchmarks/wasm.mjs"))
    medians = csv("medians", *tools, "--bin", "report", "--", *samples)
    print(medians.read_text(encoding="utf-8"), end="")
    topology = csv("topology", *bench, "topology")
    print(topology.read_text(encoding="utf-8"), end="")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--native", action="store_true", help="Measure only Rust")
    args = parser.parse_args()
    run_cli(benchmark, native=args.native)
