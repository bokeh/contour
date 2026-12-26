// example:setup
import { Engine } from '@bokeh/contour'

const grid = Engine.grid({ x: [0, 1], y: [0, 1] })
const samples = [0, 1, 0, 1]
// end-example

// example:line
const line = grid.contours(samples, [0.5], 'lines')
console.log(line.lines)
// end-example
if (String(line.lines) !== '0.5,1,0.5,0') throw Error('Expected a vertical line')

// example:band
const band = grid.contours(samples, [0.25, 0.75], 'fills')
console.log(band.fills)
// end-example
if (String(band.fills) !== '0.25,1,0.25,0,0.75,0,0.75,1,0.25,1') throw Error('Expected a closed band')
