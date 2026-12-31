# Bokeh Contour for Python

Compute isolines and filled bands on grids and triangle meshes. Python calls the Rust library through `ctypes` and returns NumPy arrays. A wheel requires Python 3.11 or later and NumPy 2 or later.

| Thermal plate · Marching triangles | Wave interference · Marching squares |
| --- | --- |
| [![Temperature bands around a bore in a triangular mesh](https://contour.bokeh.org/screenshots/thermal-plate.webp)](https://contour.bokeh.org/webassembly-demo/?scene=plate) | [![Contour bands from two wave sources on a grid](https://contour.bokeh.org/screenshots/wave-interference.webp)](https://contour.bokeh.org/webassembly-demo/?scene=waves) |

## Install

```sh
python -m pip install bokeh-contour
```

[PyPI](https://pypi.org/project/bokeh-contour/) provides wheels for macOS, Windows and Linux on x86-64 and ARM64. Only a source build needs Rust and a linker. Wheels include inline type annotations and a `py.typed` marker.

## Pyodide

For Python in a browser, use the [Pyodide 314 wheel](https://contour.bokeh.org/python/#pyodide). It includes the same Rust adapter compiled for WebAssembly. Use the default `threads=1` on this platform.

## Trace a line

```python
from bokeh_contour import Engine

with Engine.grid((0, 1), (0, 1)) as grid:
    out = grid.contours(((0, 1), (0, 1)), (0.5,), "lines")

print(out.lines)  # [[0.5, 1.0], [0.5, 0.0]]
```

Create the engine once for a fixed mesh. Pass new samples or levels on each call. To split many levels across native threads, set `threads` on `Engine.grid` or `Engine.triangulation`. Workers share topology and borrow compatible inputs by default. Set `copy_inputs=True` on `contours` for private copies of both samples and thresholds. Keep inputs stable during copying too. See [Safe usage](https://contour.bokeh.org/python-api/#safe-usage) for guidance on concurrent writers. Results remain valid after the engine closes.

See the [Python guide](https://contour.bokeh.org/python/) for a larger grid and a triangle mesh, and the [Python API](https://contour.bokeh.org/python-api/) for input shapes, offsets, limits and error handling.
