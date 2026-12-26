# example:imports
import numpy as np
from bokeh_contour import Engine

# end-example

# example:reuse
z = np.array(((0.0, 1.0), (0.0, 1.0)))
with Engine.grid((0, 1), (0, 1)) as grid:
    first = grid.contours(z, (0.5,), "lines")
    z[:] = ((0, 0), (1, 1))
    second = grid.contours(z, (0.5,), "lines")

print(first.lines, second.lines)
# end-example
np.testing.assert_array_equal(first.lines, ((0.5, 1), (0.5, 0)))
np.testing.assert_array_equal(second.lines, ((0, 0.5), (1, 0.5)))

# example:logarithmic
axis = np.logspace(0, 2, 3)
z = np.tile((0, 1, 2), (3, 1))
with Engine.grid(axis, axis) as grid:
    out = grid.contours(z, (0.5, 1.5), "lines")
print(out.lines[:, 0])
# end-example
np.testing.assert_array_equal(out.lines[:, 0], (5.5,) * 3 + (55.0,) * 3)

# example:triangles
x, y = (0, 2, 0, 3), (0, 0, 1, 2)
faces = ((0, 1, 3), (0, 3, 2))
with Engine.triangulation(x, y, faces) as mesh:
    out = mesh.contours((0, 1, 0, 1), (0.25, 0.75))
print(out.paths, out.rings)
# end-example
np.testing.assert_array_equal(out.paths, (0, 3, 6))
np.testing.assert_array_equal(out.rings, (0, 7))

# example:missing
with Engine.grid((0, 1), (0, 1)) as grid:
    out = grid.contours(((0.0, 1.0), (0.0, np.nan)), (0.5,), "lines")
print(out.lines)
# end-example
np.testing.assert_array_equal(out.lines, ((0.5, 0.5), (0.5, 0)))

# example:holes
axis = np.arange(5, dtype=float)
z = np.ones((5, 5))
z[2, 2] = np.nan
with Engine.grid(axis, axis) as grid:
    out = grid.contours(z, (0, 2), "fills")

start, stop = out.polygons[:2]
for i in range(start, stop):
    a, b = out.rings[i : i + 2]
    print("exterior" if i == start else "hole", out.fills[a:b])
# end-example
np.testing.assert_array_equal(out.bands, (0, 1))
np.testing.assert_array_equal(out.polygons, (0, 2))
assert out.rings[2] - out.rings[1] == 5
