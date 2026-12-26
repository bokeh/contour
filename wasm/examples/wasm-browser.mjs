import { gridExample, trianglesExample } from './wasm.mjs'

const response = await fetch(new URL('./contour.wasm', import.meta.url))
if (!response.ok) throw Error(response.statusText)
const bytes = await response.arrayBuffer()
export const grid = await gridExample(bytes)
export const triangles = await trianglesExample(bytes)
console.log(grid)
console.log(triangles)
