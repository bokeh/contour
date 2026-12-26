"""Time single-field extractions. See README.md for setup and interpretation."""

import argparse
import csv
import json
import math
import platform
import random
import sys
import sysconfig
from contextlib import ExitStack
from importlib.metadata import version
from itertools import pairwise
from pathlib import Path
from statistics import median
from time import perf_counter_ns, process_time_ns

import contourpy
import numpy as np
from bokeh_contour import Engine, Limits, Output
from matplotlib.backends.backend_agg import FigureCanvasAgg
from matplotlib.figure import Figure
from matplotlib.tri import Triangulation
from wasm_host import WasmEngine

CASES = (
    ("maine", 500, "both", 9),
    ("wave", 1024, "both", 9),
    ("wave", 2048, "both", 9),
    ("fixed-wave", 2048, "both", 9),
    ("smooth", 2048, "both", 9),
    ("wave", 2048, "lines", 1),
    ("wave", 2048, "lines", 9),
    ("wave", 2048, "fills", 9),
    ("wave", 2048, "both", 33),
    ("tri", 275, "both", 9),
    ("tri", 610, "lines", 9),
    ("tri", 610, "fills", 9),
    ("tri", 610, "both", 9),
    ("tri", 860, "both", 9),
    ("fixed-tri", 860, "both", 9),
)


def plate(nx):
    """Seed a jittered rectangular plate and remove faces inside its circular bore."""
    step = 100.0 / nx
    rim = max(48, round(math.tau * 8.0 / step))
    angle = np.arange(rim) * (math.tau / rim)
    x, y = np.meshgrid(
        np.linspace(-50, 50, nx + 1), np.linspace(-35, 35, round(0.7 * nx) + 1)
    )
    rng = np.random.default_rng(42)
    for coords in (x, y):
        inside = coords[1:-1, 1:-1]
        inside += rng.uniform(-0.3 * step, 0.3 * step, inside.shape)
    keep = np.hypot(x, y) > 8.0 + 0.7 * step
    x = np.concatenate((8.0 * np.cos(angle), x[keep]))
    y = np.concatenate((8.0 * np.sin(angle), y[keep]))
    faces = Triangulation(x, y).triangles
    return x, y, faces[np.any(faces >= rim, axis=1)]


def fixture(field, nx, count, frames):
    cuts = np.linspace(20.0, 100.0, count) if count > 1 else np.array((60.0,))
    if field == "tri":
        mesh = plate(nx)
        xx, yy, _ = mesh
    else:
        ny = {500: 350, 1024: 1024, 2048: 1024}[nx]
        x, y = np.linspace(-50.0, 50.0, nx), np.linspace(-35.0, 35.0, ny)
        xx, yy = x[None, :], y[:, None]
        mesh = (x, y)
    if field == "maine":
        data = np.fromfile(
            Path(__file__).resolve().parents[1] / "demos/data/stonington.bin", "u1"
        ).reshape(ny, nx)
        terrain = -48.0 + 0.4 * data[::-1]
        cuts = np.array((-32.0, -18.0, -8.0, -2.0, 0.0, 2.0, 6.0, 15.0, 30.0))

    def frame(i):
        phase = math.radians((i + 1) * 5)
        if field == "maine":
            return terrain - (0.137 + i * 0.047)
        if field == "smooth":
            return 60.0 + 30.0 * np.cos(0.07 * xx + phase) + 15.0 * np.sin(yy / 10.0)
        z = (
            60.0
            + 37.0 * np.cos(0.63 * xx + 0.1 * yy + phase) * np.sin(0.85 * yy)
            + 0.04 * xx
        )
        if field == "wave":
            z[xx * xx + yy * yy < 64.0] = np.nan
        return z

    return mesh, cuts, tuple(frame(i) for i in range(frames))


def prepare(stack, method, mesh, layers, count, initial, fixed):
    lines, fills = layers != "fills", layers != "lines"
    threads = int(method[-1]) if method[-1].isdigit() else 1
    if method.startswith(("native", "wasm")):
        cls = WasmEngine if method.startswith("wasm") else Engine
        create = cls.grid if len(mesh) == 2 else cls.triangulation
        limits = Limits(max_vertices=4_000_000) if count == 33 else Limits()
        engine = stack.enter_context(create(*mesh, threads=threads, limits=limits))
        return lambda z, cuts: engine.contours(z, cuts, layers), engine

    if method.startswith("cp"):
        options = {}
        if threads > 1:
            options.update(
                name="threaded", chunk_count=(threads // 2, 2), thread_count=threads
            )
        generator = contourpy.contour_generator(
            *mesh,
            initial,
            line_type="ChunkCombinedOffset",
            fill_type="ChunkCombinedOffsetOffset",
            corner_mask=True,
            **options,
        )
        assert generator.thread_count == threads

        def extract_grid(z, cuts):
            # Diagnostic for fixed masks only. Verify the generator sees each new field.
            if z is not initial:
                np.copyto(initial, z)
            return (
                generator.multi_lines(cuts) if lines else (),
                generator.multi_filled(cuts) if fills else (),
            )

        return extract_grid, None

    tri = Triangulation(*mesh)
    if method == "mpl":
        # Same C++ generator as TriContourSet, without constructing artists.
        def make(z):
            return generator_type(tri.get_cpp_triangulation(), z)

        cached = make(initial) if fixed else None

        def extract_tri(z, cuts):
            generator = cached if fixed else make(z)
            return (
                tuple(generator.create_contour(c) for c in cuts) if lines else (),
                tuple(generator.create_filled_contour(a, b) for a, b in pairwise(cuts))
                if fills
                else (),
            )

        return extract_tri, None

    def plot(z, cuts):
        bands = axes.tricontourf(tri, z, levels=cuts) if fills else None
        # Let the two public calls share the field's generator.
        args = (bands,) if fills else (tri, z)
        return (axes.tricontour(*args, levels=cuts) if lines else None, bands)

    return plot, None


def metric(xy, starts, filled):
    """Line length or signed area. Ignore joins between unrelated subpaths."""
    if xy is None or not len(xy):
        return 0.0
    x, y = xy.T
    if filled:
        terms = 0.5 * (x[:-1] * y[1:] - y[:-1] * x[1:])
    else:
        terms = np.hypot(np.diff(x), np.diff(y))
    terms[starts[1:] - 1] = 0.0
    return terms.sum()


def signature(method, out):
    if isinstance(out, Output):

        def packed(points, offsets, groups, filled):
            for i, j in pairwise(groups):
                start, stop = offsets[i], offsets[j]
                yield (
                    metric(points[start:stop], offsets[i:j] - start, filled),
                    stop - start,
                )

        return (
            *packed(out.lines, out.paths, out.levels, False),
            *packed(out.fills, out.rings, out.polygons[out.bands], True),
        )

    def chunks(row, filled):
        if method == "axes":
            yield (
                row.vertices,
                np.flatnonzero(row.codes == 1) if row.codes is not None else (),
            )
        else:
            for xy, offsets in zip(*row[:2], strict=True):
                if xy is not None:
                    starts = (
                        offsets[:-1]
                        if method.startswith("cp")
                        else np.flatnonzero(offsets == 1)
                    )
                    yield xy, starts

    sig = []
    for filled, rows in enumerate(out):
        if method == "axes":
            rows = rows.get_paths() if rows is not None else ()
        for row in rows:
            parts = tuple(chunks(row, filled))
            sig.append(
                (
                    sum(metric(xy, starts, filled) for xy, starts in parts),
                    sum(len(xy) for xy, _ in parts),
                )
            )
    return sig


def validate(results):
    ref = results["wasm1"]
    expected = np.array(signature("wasm1", ref))
    for method, out in results.items():
        if isinstance(out, Output):
            for a, b in zip(out, ref, strict=True):
                assert a.shape == b.shape and a.dtype == b.dtype
                assert np.array_equal(a.view("u1"), b.view("u1")), method
        else:
            actual = np.array(signature(method, out))
            np.testing.assert_allclose(
                actual[:, 0], expected[:, 0], rtol=1e-10, atol=1e-8, err_msg=method
            )
            if method not in ("cp2", "cp4"):
                np.testing.assert_array_equal(
                    actual[:, 1], expected[:, 1], err_msg=method
                )


def measure(case, repeats, starts, writer):
    field, nx, layers, count = case
    name = f"{field}-{nx}-{layers}-{count}"
    fixed = field.startswith("fixed-")
    mesh, thresholds, frames = fixture(
        field.removeprefix("fixed-"), nx, count, 1 if fixed else repeats + 2
    )
    methods = [f"{backend}{n}" for backend in ("native", "wasm") for n in (1, 2, 4)]
    methods += ("cp1", "cp2", "cp4") if len(mesh) == 2 else ("mpl", "axes")
    if fixed and "axes" in methods:
        methods.remove("axes")
    rng = random.Random(name)
    times = {m: [] for m in methods}

    def setup(stack, method, z):
        return prepare(stack, method, mesh, layers, count, z, fixed)

    def run(stack, phase, i, prepared):
        z = frames[0] if fixed else frames[i]
        cuts = thresholds + 0.047 * i if fixed else thresholds
        rng.shuffle(methods)
        results = {}
        for method in methods:
            start = perf_counter_ns()
            if phase == "fresh":
                prepared[method] = setup(stack, method, z)
            extract, engine = prepared[method]
            cpu = process_time_ns()
            ready = perf_counter_ns()
            out = extract(z, cuts)
            end = perf_counter_ns()
            cores = (process_time_ns() - cpu) / (end - ready)
            results[method] = out
            draw_ms = ""
            if method == "axes":
                before = perf_counter_ns()
                canvas.draw()
                draw_ms = (perf_counter_ns() - before) / 1e6
                for artist in out:
                    if artist is not None:
                        artist.remove()
            if phase == "warmup":
                continue
            ms = (end - ready) / 1e6
            setup_ms = (ready - start) / 1e6 if phase == "fresh" else 0.0
            memory = engine.memory_bytes if isinstance(engine, WasmEngine) else ""
            writer.writerow(
                (
                    name,
                    phase,
                    i,
                    method,
                    setup_ms,
                    ms,
                    setup_ms + ms,
                    draw_ms,
                    cores,
                    memory,
                    sum(a.nbytes for a in out) if engine else "",
                )
            )
            if phase == "reuse":
                times[method].append(ms)
        validate(results)

    for i in range(starts):
        with ExitStack() as stack:
            run(stack, "fresh", i, {})

    with ExitStack() as stack:
        prepared = {
            m: setup(
                stack,
                m,
                frames[0].copy() if not fixed and m.startswith("cp") else frames[0],
            )
            for m in methods
        }
        for i in range(repeats + 2):
            run(stack, "warmup" if i < 2 else "reuse", i, prepared)
    print(name, " ".join(f"{m}={median(t):.2f}" for m, t in times.items()), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--match", default="")
    parser.add_argument("--repeats", type=int, default=8, choices=range(1, 15))
    parser.add_argument("--starts", type=int, default=3, choices=range(1, 4))
    args = parser.parse_args()
    directory = args.directory
    directory.mkdir(exist_ok=True, parents=True)
    # Exclude lazy library loading and Wasm compilation from fresh engine setup.
    for cls in (Engine, WasmEngine):
        with cls.grid((0, 1), (0, 1)):
            pass
    info = dict(
        python=sys.version,
        architecture=platform.machine(),
        starts=args.starts,
        repeats=args.repeats,
        platform=platform.platform(),
        free_threaded=bool(sysconfig.get_config_var("Py_GIL_DISABLED")),
        gil=sys._is_gil_enabled(),
        **{
            p: version(p)
            for p in ("numpy", "wasmtime", "contourpy", "matplotlib", "bokeh-contour")
        },
    )
    print(info, flush=True)
    with (directory / "samples.csv").open("w", newline="") as f:
        writer = csv.writer(f)
        writer.writerow(
            (
                "case",
                "phase",
                "frame",
                "method",
                "setup_ms",
                "extract_ms",
                "total_ms",
                "draw_ms",
                "cpu_wall",
                "linear_bytes",
                "output_bytes",
            )
        )
        for case in CASES:
            if args.match in "-".join(map(str, case)):
                measure(case, args.repeats, args.starts, writer)
                f.flush()
    info["gil_after"] = sys._is_gil_enabled()
    (directory / "environment.json").write_text(json.dumps(info, indent=2) + "\n")
    assert info["gil"] == info["gil_after"]


if __name__ == "__main__":
    figure = Figure(figsize=(8, 5), dpi=100)
    canvas = FigureCanvasAgg(figure)
    axes = figure.subplots()
    canvas.draw()
    # Discover Matplotlib's generator once, outside all timed regions.
    probe = axes.tricontour((0, 1, 0), (0, 0, 1), (0, 1, 1), levels=(0.5,))
    generator_type = type(probe._contour_generator)
    probe.remove()
    main()
