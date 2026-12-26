import numpy as np

# example:line
from bokeh_contour import Engine

grid = Engine.grid((0, 1), (0, 1))
z = ((0, 1), (0, 1))
line = grid.contours(z, (0.5,), "lines")
print(line.lines)
# end-example

# example:band
band = grid.contours(z, (0.25, 0.75), "fills")
print(band.fills)
grid.close()
# end-example

np.testing.assert_array_equal(line.lines, ((0.5, 1), (0.5, 0)))
np.testing.assert_array_equal(
    band.fills, ((0.25, 1), (0.25, 0), (0.75, 0), (0.75, 1), (0.25, 1))
)
