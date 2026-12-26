"""Check the package as a wheel user, including inference inside a with block."""

from typing import Literal, assert_type

import numpy as np
from bokeh_contour import ContourError, Coordinates, Engine, Limits, Offsets, Output


class CustomEngine(Engine):
    """Both factories and the context manager should preserve the subclass."""


with Engine.grid((0, 1), (0, 1), limits=Limits(max_levels=5)) as grid:
    assert_type(grid, Engine)
    result = grid.contours(((0, 1), (0, 1)), (0.5,), "lines", copy_inputs=True)
    assert_type(result, Output)
    assert_type(result.lines, np.ndarray[tuple[int, Literal[2]], np.dtype[np.float64]])
    assert_type(result.paths, np.ndarray[tuple[int], np.dtype[np.uint32]])
    assert_type(result.levels, Offsets)
    assert_type(result.fills, Coordinates)
    assert_type(result.rings, Offsets)
    assert_type(result.polygons, Offsets)
    assert_type(result.bands, Offsets)

with Engine.triangulation((0, 1, 0), (0, 0, 1), ((0, 1, 2),), mask=(False,)) as mesh:
    assert_type(mesh.contours((0.0, 1.0, 0.0), (0.25, 0.75)), Output)

axis = np.array((0.0, 1.0))
x, y = np.meshgrid(axis, axis)
samples = np.ma.array(x, mask=((True, False), (False, False)))
levels = np.array((0.25, 0.5, 0.75))
limits = Limits(max_vertices=200, max_edges=200, max_levels=3)
assert_type(limits.max_vertices, int)
assert_type(limits.max_edges, int)
assert_type(limits.max_levels, int)

with CustomEngine.grid(x, y, threads=2, limits=limits) as matrix:
    assert_type(matrix, CustomEngine)
    fills = matrix.contours(samples, levels, "fills", copy_inputs=np.bool_(True))
    assert_type(fills, Output)

with CustomEngine.triangulation(
    (0, 1, 0),
    (0, 0, 1),
    np.array(((0, 1, 2),), dtype=np.uint32),
    mask=np.array((False,)),
    threads=2,
    limits=limits,
) as triangles:
    assert_type(triangles, CustomEngine)
    assert_type(triangles.contours((0, 1, 0), levels, "both"), Output)

assert_type(ContourError(-8).code, int)
