# Comparing contour implementations

Run `sh tools/bench.sh` from the repository root to measure the Rust kernel, the raw Wasm interface in [Node](wasm.mjs) and the Rust Wasmtime host. The [developer guide](../CONTRIBUTING.md#benchmarks) describes the fixtures and output.

## Python

The [Python runner](benchmark.py) compares the native Python wheel with the standalone WebAssembly module using one, two and four workers. A [development host](wasm_host.py) runs the module in Wasmtime with one instance per worker.

The runner also measures ContourPy on grids and Matplotlib on supplied triangles. Use CPython 3.14 with the pinned packages. Matplotlib’s low-level generator is an internal API.

```sh
cargo build --locked --release --target wasm32-unknown-unknown
uv venv --python 3.14 work/bench
uv pip install --python work/bench/bin/python ./python -r benchmarks/requirements-dev.txt
export MPLCONFIGDIR="$PWD/work/mpl" XDG_CACHE_HOME="$PWD/work"
work/bench/bin/python benchmarks/benchmark.py outputs/regular
```

To run just the [parity checks](parity.py) after building the module, use `sh tools/test-python.sh 3.14 --parity`.

For free threading, repeat with `3.14t`, `work/free` and `outputs/free`. Check `environment.json` for the GIL state after imports and at the end. Use `--match wave-2048-both-9` for the changing and fixed two-million-sample wave cases.

Each case measures three fresh setups and first extractions, then two warm-ups and eight extractions on a reused mesh. The runner shuffles methods within each frame and records milliseconds in `samples.csv`. Timings include input conversion, worker scheduling, merging and copying results into owned arrays. Fixture generation, imports, Wasm compilation and validation happen outside the timed region. The 33-level wave raises the vertex allowance to four million. `linear_bytes` measures Wasm capacity only.

ContourPy returns packed chunks without stitching. Its reuse test updates the shared sample buffer in place with an unchanged mask. Matplotlib reuses the same triangulation. The fixed-field cases vary thresholds and reuse the generator. Public Matplotlib calls include artist construction. The separate draw column times the Agg canvas.

The fixtures include the [Maine elevation sample](../demos/data/README.md) and irregular meshes generated once for all methods. For each frame the runner checks all seven arrays byte for byte against serial Wasm. Across libraries it checks line length per level, signed area per band and unchunked point counts, allowing paths to split at chunk boundaries.
