// Compile against the package declarations without DOM or Node type packages.
import { ContourError, Engine, type Grid, type Layers, type Limits, type Output, type Triangulation } from '@bokeh/contour'

const axes: Grid = { x: [0, 1], y: new Float64Array([0, 1]) }
const grid = Engine.grid(axes)
const z = [0, 1, 0, 1] as const
const layers: Layers = 'both'
const limits: Limits = { maxEdges: 100 }
grid.setLimits({ ...limits, maxVertices: 100, maxLevels: 2 })
const output = grid.contours(z, new Float32Array([0.25, 0.75]), layers) satisfies Output
const coordinates = [output.lines, output.fills] satisfies Float64Array[]
const offsets = [output.paths, output.levels, output.rings, output.polygons, output.bands] satisfies Uint32Array[]
// Every result buffer can be passed to a worker's transfer list.
const transferBuffers: ArrayBuffer[] = [...coordinates, ...offsets].map(array => array.buffer)
const code: number = new ContourError(-9).code

const matrix = { x: Float64Array.of(0, 2, 1, 3), y: [0, 0, 1, 1], nx: 2, ny: 2 } satisfies Grid
Engine.grid(matrix).contours(z, [0.25, 0.75], 'fills')
Engine.grid({ ...axes, x: matrix.x, nx: 2 }).contours(z, [0.5])

const mesh: Triangulation = {
  x: [0, 2, 0, 3], y: [0, 0, 1, 2],
  triangles: [[0, 1, 3], [0, 3, 2]] as const, mask: [false, true],
}
Engine.triangulation(mesh).contours(z, [0.5], 'lines')
Engine.triangulation({ ...mesh, triangles: Uint32Array.of(0, 1, 3, 0, 3, 2), mask: Uint8Array.of(0, 1) })
Engine.triangulation({ ...mesh, triangles: [Uint16Array.of(0, 1, 3), Uint16Array.of(0, 3, 2)] })
grid.setLimits()

// @ts-expect-error An engine needs a grid or an explicit mesh.
void new Engine()
// @ts-expect-error Triangle connectivity is required.
Engine.triangulation(axes)
// @ts-expect-error Face masks belong to triangular meshes.
Engine.grid({ ...axes, mask: [true] })
// @ts-expect-error Coordinate matrices must be flat.
Engine.grid({ ...matrix, x: [[0, 2], [1, 3]] })
// @ts-expect-error Grid dimensions must be numbers.
Engine.grid({ ...matrix, nx: '2' })
// @ts-expect-error Use the public limit names.
grid.setLimits({ max_vertices: 10 })
// @ts-expect-error Vertex limits must be numbers.
grid.setLimits({ maxVertices: '100' })
// @ts-expect-error An edge limit is a count.
grid.setLimits({ maxEdges: false })
// @ts-expect-error Omit an optional limit to use its default.
grid.setLimits({ maxLevels: undefined })
// @ts-expect-error BigInt indices cannot be mixed with number coordinates.
Engine.triangulation({ ...mesh, triangles: BigUint64Array.of(0n, 1n, 3n) })
// @ts-expect-error Use flat, row-major values.
grid.contours([[0, 1], [0, 1]], [0.5])
// @ts-expect-error The JS API does not expose the numeric ABI flags.
grid.contours(z, [0.5], 1)
// @ts-expect-error Layer names are restricted to 'lines', 'fills' and 'both'.
grid.contours(z, [0.5], 'line')
// @ts-expect-error Offsets must not be mistaken for coordinates.
const coords: Float64Array = output.paths
// @ts-expect-error The module's linear memory is private.
void grid.memory

void [transferBuffers, code, coords]
