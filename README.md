# Bokeh Contour

[![CI](https://img.shields.io/github/actions/workflow/status/bokeh/contour/ci.yml?branch=main&label=CI)](https://github.com/bokeh/contour/actions/workflows/ci.yml)
[![Combined line coverage](https://raw.githubusercontent.com/bokeh/contour/coverage/coverage.svg)](https://github.com/bokeh/contour/tree/coverage)
[![Documentation](https://img.shields.io/badge/docs-guide-146b87)](https://contour.bokeh.org/)
[![crates.io](https://img.shields.io/crates/v/bokeh-contour)](https://crates.io/crates/bokeh-contour)
[![npm](https://img.shields.io/npm/v/@bokeh/contour)](https://www.npmjs.com/package/@bokeh/contour)
[![PyPI](https://img.shields.io/pypi/v/bokeh-contour)](https://pypi.org/project/bokeh-contour/)
[![License: BSD 3-Clause](https://img.shields.io/badge/license-BSD--3--Clause-146b87)](LICENSE.txt)

**Bokeh Contour** is a Rust library for computing contour lines and filled bands on grids and triangular meshes. Use it natively from Rust and Python, or through WebAssembly from TypeScript, JavaScript and Python in Pyodide. The Rust kernel has no dependencies and uses only safe Rust.

Marching squares operates on grid cells. Marching triangles follows the connectivity you supply, including open boundaries and cutouts. Both use 64-bit coordinates. The WebAssembly module has no host imports and exposes a [versioned binary interface](wasm/ABI.md).

| Thermal plate · Marching triangles | Wave interference · Marching squares |
| --- | --- |
| [<img src="demos/screenshots/thermal-plate.webp" alt="Temperature bands on a triangular mesh refined around a heat source and circular bore" width="440">](https://contour.bokeh.org/webassembly-demo/?scene=plate) | [<img src="demos/screenshots/wave-interference.webp" alt="Blue and orange wave fronts from two sources with a bold zero contour" width="440">](https://contour.bokeh.org/webassembly-demo/?scene=waves) |

## Try it

Start with the [Quickstart](https://contour.bokeh.org/quickstart/) for two small examples with Rust, TypeScript, Python and raw Wasm tabs.

See [Howtos](https://contour.bokeh.org/#howtos) to reuse a grid, supply a triangle mesh, handle missing samples or read polygon holes.

## Install

| Interface | Install in your project | Import |
| --- | --- | --- |
| [Rust](https://contour.bokeh.org/rust/) | `cargo add bokeh-contour` | `use contour::{Engine, Layers};` |
| [TypeScript or JavaScript](typescript/README.md) | `npm install @bokeh/contour` | `import { Engine } from "@bokeh/contour"` |
| [Python](python/README.md) | `python -m pip install bokeh-contour` | `from bokeh_contour import Engine` |

The npm package includes WebAssembly. Python wheels include the compiled library and use NumPy. For Python in a browser, see [Pyodide](https://contour.bokeh.org/python/#pyodide). To use the standalone module, [download the Wasm bundle](https://github.com/bokeh/contour/releases/latest).

## Run the Rust examples

With Rustup and Cargo installed, run either example from the repository root.

```sh
cargo run --example grid
cargo run --example triangles
```

The [grid example](rust/examples/grid.rs) reuses one grid with two sets of samples. The [triangle example](rust/examples/triangles.rs) prints the two isolines and the closed ring of the band between them. Both use only the kernel.

## Use the library

To add the dependency by hand, use the package name in `Cargo.toml`.

```toml
[dependencies]
bokeh-contour = "0.1"
```

A field rising from zero on the left edge of a square to one on the right has a vertical contour at 0.5.

```rust
use contour::{Engine, Layers};

fn main() -> contour::Result<()> {
    let mut grid = Engine::grid(2, 2, vec![0., 1.], vec![0., 1.])?;
    let contours = grid.contours(&[0., 1., 0., 1.], &[0.5], Layers::Lines)?;
    assert_eq!(contours.lines, [[0.5, 1.], [0.5, 0.]]);
    Ok(())
}
```

The last argument selects `Layers::Lines`, `Layers::Fills` or `Layers::Both`. Call `contours` again with a new field to reuse the mesh. Use [`set_limits`](rust/docs/API.md#limits) to bound the number of output vertices, intermediate edges and thresholds per call. The [native guide](rust/docs/API.md) covers triangles, masks and how to read the output buffers. Rust applications targeting WebAssembly can set `default-features = false` on their dependency to omit the raw ABI exports.

## Package sizes

| File | Approximate size |
| --- | ---: |
| Rust source archive (`bokeh-contour`) | 56 KiB |
| npm archive (`@bokeh/contour`, including WebAssembly) | 76 KiB |
| Native Python wheel (excluding NumPy) | 119–283 KiB |
| Pyodide wheel (excluding Pyodide and NumPy) | 67 KiB |
| Standalone `contour.wasm` | 123 KiB raw, 46 KiB gzipped |

These sizes are for 0.1.1 builds. The native Python range covers 8 wheels.

## Explore the demos

Run [Contour Lab](demos/README.md) to explore ten interactive fields. Drag a heat source across a perforated plate, turn the flow around a cylinder on a polar grid or change the water level around the Maine islands.

```sh
cargo run --release -p contour-demo
```

To try both marching methods in a browser, use a POSIX shell and `base64`, run `sh tools/docs.sh` and open `target/interactive/doc/contour/wasm.html`. The [WebAssembly demo](demos/README.md#browser-demo) also runs offline as a single HTML file.

For static plots, the [SVG examples](demos/README.md#svg-examples) render the thermal plate and wave interference without a window system.

## Documentation

The guide is available at [contour.bokeh.org](https://contour.bokeh.org/). Its reader routes cover [Rust](https://contour.bokeh.org/rust/), [TypeScript](https://contour.bokeh.org/typescript/), [Python](https://contour.bokeh.org/python/) and [raw WebAssembly](https://contour.bokeh.org/webassembly/), with mesh and geometry explanations and working examples. See the [release notes](releases/) for changes by version.

For raw WebAssembly, `python tools/dev.py check` builds the modules and executes the [grid and triangle examples](wasm/examples/wasm.mjs). Run `node wasm/examples/check-wasm.mjs` to repeat their assertions against the built module. The [browser loader](wasm/examples/wasm-browser.mjs) shows how to fetch the module alongside your page.

Look up signatures and types in the [Rust API](https://contour.bokeh.org/api/contour/), [TypeScript API](https://contour.bokeh.org/typescript-api/) and [Python API](https://contour.bokeh.org/python-api/) references. The [WebAssembly interface](wasm/ABI.md) specifies the memory layout and error codes for direct calls to the module. See [CONTRIBUTING.md](CONTRIBUTING.md) for build, benchmark and release instructions.

## Development

Use `cargo test --locked` for the kernel, `python tools/dev.py check` for the Rust workspace and WebAssembly, `npm test --prefix typescript` for the npm package and `python tools/dev.py python` for the Python wheel. See [CONTRIBUTING.md](CONTRIBUTING.md) for prerequisites and focused runs. The native API is provisional. The [geometry contract and limits](rust/docs/API.md) describe the shared kernel. The [Python API](https://contour.bokeh.org/python-api/#limits) explains how limits apply across workers.

## License

Bokeh Contour is distributed under the [BSD 3-Clause License](LICENSE.txt).
