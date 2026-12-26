# example:field
import numpy as np
from bokeh_contour import Engine

x = np.linspace(-4, 4, 512)
y = np.linspace(-3, 3, 384)
z = np.sin(x) + np.cos(y[:, None])
cuts = np.linspace(-2, 2, 9)

with Engine.grid(x, y) as grid:
    result = grid.contours(z, cuts)
    other = grid.contours(-z, cuts, "lines")
# end-example

# example:paths
i = 4  # The zero contour
for path in range(result.levels[i], result.levels[i + 1]):
    start, end = result.paths[path : path + 2]
    xy = result.lines[start:end]
    print(len(xy), "points")
# end-example

assert len(result.lines) and len(result.fills)
assert len(other.lines) and not len(other.fills)
assert result.levels[i] < result.levels[i + 1]
