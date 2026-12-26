// example:grid
import { Engine } from '@bokeh/contour'

const columns = Array.from({length: 181}, (_, i) => i)
const rows = Array.from({length: 81}, (_, i) => i)
const elevation = rows.flatMap(y => columns.map(x => height(x, y)))
const grid = Engine.grid({x: columns, y: rows})
// end-example

// example:height
// A synthetic island chain. Elevations are in metres above a fixed datum.
function height(x: number, y: number) {
  const u = x + 3*Math.sin(y/6) + 1.2*Math.sin(x/4 + y/3)
  const v = y + 4*Math.sin(x/12) + 1.5*Math.cos(x/3 - y/5)
  const hill = (cx: number, cy: number, rx: number, ry: number) =>
    Math.exp(-(((u - cx)/rx)**2 + ((v - cy)/ry)**2))
  return -30 + 60*hill(46, 41, 28, 20) + 53*hill(103, 37, 26, 18)
    + 43*hill(144, 49, 13, 12) + 32*hill(77, 21, 12, 9)
    + 2.5*Math.sin(x/4)*Math.cos(y/3) + 0.5*Math.sin(x + y/2)*Math.cos(y)
}
// end-example

// example:tide
export function tide(water: number) {
  const steps = [-22, -14, -8, -4, -2, 0, 2, 5, 10, 16, 24]
  const thresholds = [-100, ...steps.map(step => water + step), 100]
  const result = grid.contours(elevation, thresholds, 'both')
  const coast = thresholds.indexOf(water)
  const first = result.levels[coast]!
  const last = result.levels[coast + 1]!
  return {result, first, last}
}
// end-example

// example:svg
// Each SVG subpath starts at one path or ring offset. Preserve the winding
// of the rings so holes stay open when the whole band is filled.
function path(xy: Float64Array, offsets: Uint32Array, start: number, end: number) {
  let d = ''
  for (let i = start; i < end; i++) {
    const first = offsets[i]!
    for (let j = first; j < offsets[i + 1]!; j++) {
      d += (j === first ? 'M' : 'L') + xy[2*j]!.toFixed(2) + ' ' + xy[2*j + 1]!.toFixed(2)
    }
  }
  return d
}
// end-example

// example:paths
export function islandMap(water: number) {
  const {result, first, last} = tide(water)
  const {bands, polygons, rings, fills, paths, lines} = result
  const ringAt = (band: number) => polygons[bands[band]!]!
  const bandPaths = Array.from({length: bands.length - 1}, (_, i) =>
    path(fills, rings, ringAt(i), ringAt(i + 1)))
  return {bandPaths, shoreline: path(lines, paths, first, last), count: last - first}
}
// end-example
