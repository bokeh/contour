import copy
import pickle
import sys
from concurrent.futures import ThreadPoolExecutor
from itertools import pairwise

import numpy as np
import pytest
from bokeh_contour import ContourError, Engine, Limits, Output

PYODIDE = sys.platform == "emscripten"
requires_threads = pytest.mark.skipif(PYODIDE, reason="Pyodide has no worker threads")


def worker_counts(parallel):
    return pytest.mark.parametrize("threads", (1,) if PYODIDE else (1, parallel))


FIELD = ((0, 1), (0, 1))
CUTS = (0.25, 0.5, 0.75)


def square(**kwargs):
    return Engine.grid((0, 1), (0, 1), **kwargs)


def same(actual, expected):
    assert isinstance(actual, Output)
    for a, b in zip(actual, expected, strict=True):
        assert a.flags.owndata
        assert (a.shape, a.dtype, a.tobytes()) == (b.shape, b.dtype, b.tobytes())


def same_with_rotations(actual, expected):
    # At exact contacts, point IDs break ties when choosing a cycle's start.
    for name in ("paths", "levels", "rings", "polygons", "bands"):
        np.testing.assert_array_equal(getattr(actual, name), getattr(expected, name))
    for a, b, offsets in (
        (actual.lines, expected.lines, actual.paths),
        (actual.fills, expected.fills, actual.rings),
    ):
        if np.array_equal(a, b):
            continue
        for i, j in pairwise(offsets):
            left, right = a[i:j], b[i:j]
            if not np.array_equal(left, right):
                np.testing.assert_equal(left[0], left[-1])
                np.testing.assert_equal(right[0], right[-1])
                starts = np.flatnonzero((left[:-1] == right[0]).all(axis=1))
                assert any(
                    np.array_equal(np.roll(left[:-1], -k, axis=0), right[:-1])
                    for k in starts
                )


@worker_counts(4)
def test_empty_levels_and_bands(threads):
    with square(threads=threads) as grid:
        out = grid.contours(FIELD, (-2, -1, 0.5, 2, 3))
    assert out._fields == (
        "lines",
        "paths",
        "levels",
        "fills",
        "rings",
        "polygons",
        "bands",
    )
    np.testing.assert_array_equal(out.lines, ((0.5, 1), (0.5, 0)))
    np.testing.assert_array_equal(out.paths, (0, 2))
    np.testing.assert_array_equal(out.levels, (0, 0, 0, 1, 1, 1))
    np.testing.assert_array_equal(out.rings, (0, 5, 10))
    np.testing.assert_array_equal(out.polygons, (0, 1, 2))
    np.testing.assert_array_equal(out.bands, (0, 0, 1, 2, 2))
    for a in out:
        assert a.dtype == (np.float64 if a.ndim == 2 else np.uint32)


@requires_threads
@pytest.mark.parametrize("threads", (2, 3, 4))
def test_grid_reuse(threads):
    rng = np.random.default_rng(42)
    x, y = np.meshgrid(np.arange(33), np.arange(20))
    x = x + 0.1 * np.sin(y)
    with Engine.grid(x, y) as ref, Engine.grid(x, y, threads=threads) as grid:
        x.fill(0)
        for n in (2, 8, 9, 1, 17, 4):
            z = rng.integers(-4, 5, (20, 33)).astype(float)
            z[2:n, 3] = np.nan
            z = z[:, ::-1]
            cuts = np.linspace(-5, 5, n) if n > 1 else (0,)
            for layers in ("lines", "fills", "both"):
                if layers == "fills" and n == 1:
                    continue
                same_with_rotations(
                    grid.contours(z, cuts, layers), ref.contours(z, cuts, layers)
                )


@worker_counts(3)
def test_holes_and_masked_integer_samples(threads):
    z = np.ma.ones((5, 7), dtype=int)
    z[2, (2, 4)] = np.ma.masked
    cuts = (-np.inf, 0, 2, np.inf)
    with Engine.grid(range(7), range(5), threads=threads) as grid:
        out = grid.contours(z, cuts, "fills")
        same(out, grid.contours(z.astype(float).filled(np.nan), cuts, "fills"))
    assert out.lines.shape == (0, 2)
    np.testing.assert_array_equal(out.paths, (0,))
    np.testing.assert_array_equal(out.levels, (0,))
    np.testing.assert_array_equal(out.bands, (0, 0, 1, 1))
    np.testing.assert_array_equal(out.polygons, (0, 3))
    areas = []
    for i, j in pairwise(out.rings):
        ring = out.fills[i:j]
        np.testing.assert_equal(ring[0], ring[-1])
        x, y = ring.T
        areas.append((x[:-1] @ y[1:] - y[:-1] @ x[1:]) / 2)
    np.testing.assert_array_equal(areas, (24, -2, -2))


@worker_counts(2)
@pytest.mark.parametrize("copy_inputs", (False, True))
def test_masked_rows_match_a_stacked_field(threads, copy_inputs):
    row = np.ma.array([0, 1], mask=[True, False])
    with square(threads=threads) as grid:
        for rows in ([row, [0, 1]], ((0, 1), row)):
            expected = grid.contours(np.ma.stack(rows), CUTS)
            same(grid.contours(rows, CUTS, copy_inputs=copy_inputs), expected)


@pytest.mark.filterwarnings("error")
@pytest.mark.parametrize("copy_inputs", (False, True))
@pytest.mark.parametrize("missing", (np.ma.array(1, mask=True), np.ma.masked))
def test_masked_scalars_match_a_masked_grid(missing, copy_inputs):
    field = np.ma.array(FIELD, mask=((False, True), (False, False)))
    with square() as grid:
        expected = grid.contours(field, CUTS)
        for rows in ([[0, missing], [0, 1]], ((0, missing), (0, 1))):
            same(grid.contours(rows, CUTS, copy_inputs=copy_inputs), expected)


def test_masked_rows_and_individual_samples_can_be_mixed():
    row = np.ma.array([0, 1], mask=[True, False])
    rows = [row, [0, np.ma.array(1, mask=True)]]
    with square() as grid:
        same(grid.contours(rows, CUTS), grid.contours([[np.nan, 1], [0, np.nan]], CUTS))
    with pytest.raises(ValueError, match="Only z"):
        Engine.grid([[0, np.ma.array(1, mask=True)], [0, 1]], (0, 1))


def test_masked_rows_are_invalid_outside_samples():
    row = np.ma.array([0, 1], mask=[True, False])
    with pytest.raises(ValueError, match="Only z"):
        Engine.grid([(0, 1), row], (0, 1))
    face = np.ma.array([0, 1, 2], mask=[False, False, True])
    with pytest.raises(ValueError, match="Only z"):
        Engine.triangulation((0, 1, 0), (0, 0, 1), [face])


@worker_counts(4)
def test_supplied_faces_and_mask_are_copied(threads):
    x, y = (0, 2, 0, 3), (0, 0, 1, 2)
    faces = np.array(((0, 1, 3), (0, 3, 2)))
    mask = [0, 255]
    with (
        Engine.triangulation(x, y, faces, mask=mask, threads=threads) as mesh,
        Engine.triangulation(x, y, faces[:1]) as ref,
    ):
        faces.fill(0)
        mask[1] = 0
        for z in ((0, 1, 0, 1), (1, 0, 1, np.inf), (1, 0, 1, 0)):
            for layers in ("lines", "fills", "both"):
                same(mesh.contours(z, CUTS, layers), ref.contours(z, CUTS, layers))
        np.testing.assert_array_equal(mesh.contours(z, CUTS).paths, (0, 2, 4, 6))


@worker_counts(4)
def test_owned_arrays_and_close(threads):
    check_owned_arrays_and_close(square(threads=threads))


def check_owned_arrays_and_close(g):
    with g:
        out = g.contours(FIELD, CUTS)
        snapshot = tuple(a.copy() for a in out)
        g.contours(FIELD, np.linspace(0, 1, 4000))
        same(out, snapshot)
        for a in out:
            a.fill(0)
        saved = g.contours(FIELD, CUTS)
    g.close()
    same(saved, snapshot)
    with pytest.raises(RuntimeError, match="closed"):
        g.contours(FIELD, CUTS)


@requires_threads
def test_concurrent_callers():
    fields = np.random.default_rng(42).normal(size=(12, 12, 12))
    with (
        Engine.grid(range(12), range(12), threads=3) as grid,
        Engine.grid(range(12), range(12)) as ref,
        ThreadPoolExecutor(4) as pool,
    ):
        results = pool.map(lambda z: grid.contours(z, CUTS), fields)
        for z, result in zip(fields, results, strict=True):
            same(result, ref.contours(z, CUTS))


@pytest.mark.parametrize(
    "cuts,layers",
    (
        ((), "both"),
        ((1,), "fills"),
        ((0, 1, 1, 2), "lines"),
        ((0, 2, 1, 3), "lines"),
        ((0, np.nan), "both"),
        (((0, 1),), "both"),
        (CUTS, "other"),
    ),
)
@worker_counts(4)
def test_reject_invalid_global_levels(cuts, layers, threads):
    with square(threads=threads) as g:
        with pytest.raises(ContourError) as error:
            g.contours(FIELD, cuts, layers)
        assert error.value.code == -7


@pytest.mark.parametrize(
    "limits,code",
    (
        (Limits(max_vertices=15), -9),
        (Limits(max_edges=3), -10),
        (Limits(max_levels=2), -11),
    ),
)
@worker_counts(2)
def test_limits_and_retry(limits, code, threads):
    with square(threads=threads, limits=limits) as g:
        with pytest.raises(ContourError) as error:
            g.contours(FIELD, CUTS)
        assert error.value.code == code
        np.testing.assert_array_equal(g.contours(FIELD, (0.5,)).bands, (0,))


@requires_threads
def test_vertex_limit_excludes_duplicate_line():
    with square(threads=2, limits=Limits(max_vertices=16)) as g:
        out = g.contours(FIELD, CUTS)
        assert len(out.lines) + len(out.fills) == 16


@worker_counts(2)
def test_single_axis_matrix_and_zero_budget(threads):
    with Engine.grid(
        ((0, 1), (0, 1)), (0, 1), threads=threads, limits=Limits(0, 0, 2)
    ) as g:
        out = g.contours(FIELD, (-2, -1), "lines")
        np.testing.assert_array_equal(out.levels, (0, 0, 0))
        with pytest.raises(ContourError) as error:
            g.contours(FIELD, (-1, 0.5), "lines")
        assert error.value.code == -10


@pytest.mark.skipif(not PYODIDE, reason="Pyodide only")
def test_pyodide_rejects_threads_at_construction():
    with pytest.raises(ValueError, match="threads=1"):
        square(threads=2)
    with pytest.raises(ValueError, match="threads=1"):
        Engine.triangulation((0, 1, 0), (0, 0, 1), ((0, 1, 2),), threads=2)


@pytest.mark.parametrize(
    "x,y",
    (
        (0, (0, 1)),
        ((0, 1), np.zeros((2, 2, 1))),
        ((0, 1), ((0, 0, 0), (1, 1, 1))),
    ),
)
def test_invalid_grid_shape(x, y):
    with pytest.raises(ContourError) as error:
        Engine.grid(x, y)
    assert error.value.code == -8


def test_oversized_grid_is_rejected_before_worker_creation(monkeypatch):
    def unexpected_worker(*args):
        pytest.fail("Oversized grid reached the native adapter")

    monkeypatch.setattr("bokeh_contour.native.NativeWorker", unexpected_worker)
    # Two small axes imply 2**32 vertices without allocating the field.
    axis = np.arange(2**16, dtype=np.float64)
    with pytest.raises(ContourError) as error:
        Engine.grid(axis, axis)
    assert error.value.code == -8


@pytest.mark.parametrize(
    "x,y,faces",
    (
        (((0, 1, 0),), ((0, 0, 1),), ((0, 1, 2),)),
        ((0, 1, 0), (0, 1), ((0, 1, 2),)),
        ((0, 1, 0), (0, 0, 1), (0, 1, 2)),
        ((0, 1, 0), (0, 0, 1), ((0, 1),)),
    ),
)
def test_invalid_triangulation_shape(x, y, faces):
    with pytest.raises(ContourError) as error:
        Engine.triangulation(x, y, faces)
    assert error.value.code == -8


def test_invalid_mesh_and_input():
    with pytest.raises(ValueError):
        square(threads=0)
    with pytest.raises(ValueError):
        square(limits=Limits(max_edges=2**32))
    with square() as g, pytest.raises(ContourError):
        g.contours((0, 1, 0, 1), CUTS)
    for index in (-1, 3, 2**32):
        with pytest.raises(ContourError, match="Vertex index") as error:
            Engine.triangulation((0, 1, 0), (0, 0, 1), ((0, 1, index),))
        assert error.value.code == -2
    with pytest.raises(TypeError):
        Engine.triangulation((0, 1, 0), (0, 0, 1), ((0, 1, 1.5),))
    with pytest.raises(ContourError):
        Engine.triangulation((0, 1, 0), (0, 0, 1), ((0, 1, 2),), mask=(0, 1))
    with Engine.grid((0, np.inf), (0, 1)) as g:
        with pytest.raises(ContourError) as error:
            g.contours(FIELD, CUTS)
        assert error.value.code == -1


def test_unknown_error_preserves_code():
    error = ContourError(-999)
    assert error.code == -999
    assert str(error) == "Contour kernel error -999"


def pickle_round_trip(error):
    return pickle.loads(pickle.dumps(error))


@pytest.mark.parametrize("code", (-7, -999))
@pytest.mark.parametrize("restore", (copy.copy, copy.deepcopy, pickle_round_trip))
def test_contour_error_round_trip(code, restore):
    error = ContourError(code)
    error.add_note("While contouring frame 3")
    restored = error
    for _ in range(2):
        restored = restore(restored)
        assert type(restored) is ContourError
        assert restored.code == code
        assert restored.args == error.args
        assert restored.__notes__ == error.__notes__


def test_native_only_api():
    with pytest.raises(TypeError, match="backend"):
        square(backend="native")
    with pytest.raises(TypeError, match="backend"):
        Engine.triangulation((0, 1, 0), (0, 0, 1), ((0, 1, 2),), backend="wasm")
    with square() as grid:
        assert not hasattr(grid, "memory_bytes")


def misaligned(data, dtype):
    src = np.asarray(data, dtype=dtype)
    dest = np.ndarray(
        src.shape, dtype=dtype, buffer=bytearray(src.nbytes + 1), offset=1
    )
    assert dest.flags.c_contiguous and not dest.flags.aligned
    dest[:] = src
    dest.setflags(write=False)
    return dest


@worker_counts(2)
def test_native_readonly_unaligned_and_byteswapped(threads):
    with (
        Engine.grid(
            misaligned((0, 1), "f8"), np.array((0, 1), dtype=">f8"), threads=threads
        ) as grid,
        square() as reference,
    ):
        same(
            grid.contours(misaligned(FIELD, "f8"), misaligned(CUTS, "f8")),
            reference.contours(FIELD, CUTS),
        )

    x, y = (0, 2, 0, 3), (0, 0, 1, 2)
    faces = ((0, 1, 3), (0, 3, 2))
    z = (0, 1, 0, 1)
    with (
        Engine.triangulation(x, y, misaligned(faces, "u4"), mask=(1, 0)) as mesh,
        Engine.triangulation(x, y, faces[1:]) as ref,
    ):
        same(mesh.contours(z, CUTS), ref.contours(z, CUTS))
