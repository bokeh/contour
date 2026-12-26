import { messages } from './errors.js'
import binary from './kernel.js'

/** One coordinate per column and row, or flattened row-major coordinate matrices. */
export interface Grid {
  x: ArrayLike<number>
  y: ArrayLike<number>
  /** Column count. Defaults to x.length for an axis. */
  nx?: number
  /** Row count. Defaults to y.length for an axis. */
  ny?: number
}

export interface Triangulation {
  x: ArrayLike<number>
  y: ArrayLike<number>
  /** Zero-based triples, either one row per face or a flat buffer. */
  triangles: ArrayLike<number> | readonly ArrayLike<number>[]
  /** One boolean or byte per face. True or nonzero excludes the face. */
  mask?: readonly boolean[] | ArrayLike<number>
}

export type Layers = 'lines' | 'fills' | 'both'

export interface Limits {
  /** Total line and ring vertices, including closing points. Default 2,000,000. */
  maxVertices?: number
  /** Candidate contour segments, plus each nonempty domain boundary edge per band. Default 4,000,000. */
  maxEdges?: number
  /** Number of thresholds, including empty levels. Default 65,536. */
  maxLevels?: number
}

/** Packed geometry. Offsets index the next inner buffer, counting points in coordinate buffers. */
export interface Output {
  /** Alternating x and y coordinates of isolines. */
  lines: Float64Array<ArrayBuffer>
  /** Point offsets into lines. */
  paths: Uint32Array<ArrayBuffer>
  /** Path offsets per threshold. */
  levels: Uint32Array<ArrayBuffer>
  /** Alternating x and y coordinates of closed polygon rings. */
  fills: Float64Array<ArrayBuffer>
  /** Point offsets into fills. */
  rings: Uint32Array<ArrayBuffer>
  /** Ring offsets per polygon. The first ring is its exterior. */
  polygons: Uint32Array<ArrayBuffer>
  /** Polygon offsets per interval between thresholds. */
  bands: Uint32Array<ArrayBuffer>
}

/** The negative code is shared with the Rust and WebAssembly interfaces. */
export class ContourError extends Error {
  readonly code: number

  constructor(code: number) {
    super(messages.get(code) ?? `Contour kernel error ${code}`)
    this.name = 'ContourError'
    this.code = code
  }
}

interface Kernel {
  memory: WebAssembly.Memory
  setup(n: number, nx: number, faces: number, lx: number, ly: number): number
  levels(n: number): number
  set_limits(vertices: number, edges: number, levels: number): void
  run(flags: number): number
}

function check(address: number): number {
  if (address < 0) throw new ContourError(address)
  return address
}

// WebAssembly silently truncates fractional and oversized integer arguments.
function uint(n: number): number {
  if (!Number.isInteger(n) || n < 0 || n > 0xffffffff) {
    throw new RangeError('Expected an unsigned 32-bit integer')
  }
  return n
}

// Intrinsic getters read storage metadata rather than shadowable public properties.
const typedArrayPrototype = Object.getPrototypeOf(Float64Array.prototype)
const typedArrayLength = Object.getOwnPropertyDescriptor(typedArrayPrototype, 'length')!.get!
const typedArrayName = Object.getOwnPropertyDescriptor(typedArrayPrototype, Symbol.toStringTag)!.get!

// Use the length reserved by the kernel even for array-like inputs with getters.
function copy(buffer: ArrayBuffer, address: number, length: number, values: ArrayLike<number>): void {
  const dest = new Float64Array(buffer, address, length)
  if (ArrayBuffer.isView(values) && typedArrayName.call(values) !== undefined) {
    // Public length metadata can be shadowed. A short set would leave stale input.
    if (typedArrayLength.call(values) !== length) throw new ContourError(-8)
    dest.set(values)
  } else {
    for (let i = 0; i < dest.length; i++) {
      const value = values[i]
      if (typeof value !== 'number') throw new TypeError('Expected a flat array of numbers')
      dest[i] = value
    }
  }
}

function isPacked(triangles: Triangulation['triangles']): triangles is ArrayLike<number> {
  return typeof triangles[0] === 'number'
}

// Check indices before Uint32Array assignment can truncate or wrap them.
function copyIndices(dest: Uint32Array, start: number, src: ArrayLike<number> | undefined, count: number, n: number): void {
  if (src?.length !== count) throw new ContourError(-8)
  for (let i = 0; i < count; i++) {
    const v = src[i]
    if (v === undefined || !Number.isInteger(v) || v < 0 || v >= n) throw new ContourError(-2)
    dest[start + i] = v
  }
}

// Compile on first use. Every instance has separate linear memory and topology.
let compiled: WebAssembly.Module | undefined

// ABI v1 descriptors are fixed-length sequences of little-endian u32 words.
function descriptor(buffer: ArrayBuffer, address: number, words: number) {
  const view = new DataView(buffer, address, 4*words)
  return (i: number) => view.getUint32(4*i, true)
}

function setup(x: ArrayLike<number>, y: ArrayLike<number>, n: number, nx: number, faces: number) {
  compiled ??= new WebAssembly.Module(Uint8Array.from(atob(binary), c => c.charCodeAt(0)))
  const kernel = new WebAssembly.Instance(compiled).exports as unknown as Kernel
  const lx = uint(x.length)
  const ly = uint(y.length)
  const ptr = check(kernel.setup(uint(n), nx, uint(faces), lx, ly))
  const {buffer} = kernel.memory
  const word = descriptor(buffer, ptr, 5)
  copy(buffer, word(0), lx, x)
  copy(buffer, word(1), ly, y)
  return {kernel, zp: word(2), tp: word(3), mp: word(4)}
}

// Reacquire the buffer after run, which can grow memory. Copy all seven arrays
// so callers can retain results while the engine reuses its scratch space.
function snapshot(buffer: ArrayBuffer, address: number): Output {
  const word = descriptor(buffer, address, 14)
  const points = (i: number) => new Float64Array(buffer, word(2*i), 2*word(2*i + 1)).slice()
  const offsets = (i: number) => new Uint32Array(buffer, word(2*i), word(2*i + 1)).slice()
  return {
    lines: points(0), paths: offsets(1), levels: offsets(2),
    fills: points(3), rings: offsets(4), polygons: offsets(5), bands: offsets(6),
  }
}

/** A fixed mesh with reusable storage for successive scalar fields. */
export class Engine {
  readonly #kernel: Kernel
  readonly #n: number
  readonly #zp: number
  #running = false

  private constructor(kernel: Kernel, n: number, zp: number) {
    this.#kernel = kernel
    this.#n = n
    this.#zp = zp
  }

  /** Copy a grid. Supply nx or ny when that coordinate is a full matrix. */
  static grid({x, y, nx = x.length, ny = y.length}: Grid): Engine {
    if (uint(nx) < 2 || uint(ny) < 2) throw new ContourError(-8)
    const n = nx*ny
    const {kernel, zp} = setup(x, y, n, nx, 0)
    return new Engine(kernel, n, zp)
  }

  /** Copy the supplied connectivity without resampling or triangulating. */
  static triangulation({x, y, triangles, mask}: Triangulation): Engine {
    const n = x.length
    const flat = isPacked(triangles)
    const count = flat ? triangles.length/3 : triangles.length
    if (!Number.isInteger(count) || (mask != null && mask.length !== count)) {
      throw new ContourError(-8)
    }
    const {kernel, zp, tp, mp} = setup(x, y, n, 0, count)
    const {buffer} = kernel.memory
    const indices = new Uint32Array(buffer, tp, 3*count)
    if (flat) {
      copyIndices(indices, 0, triangles, indices.length, n)
    } else {
      for (let i = 0; i < count; i++) copyIndices(indices, 3*i, triangles[i], 3, n)
    }
    if (mask != null) {
      const excluded = new Uint8Array(buffer, mp, count)
      for (let i = 0; i < count; i++) {
        const value = mask[i]
        const byte = typeof value === 'boolean' ? Number(value) : value
        if (byte === undefined || !Number.isInteger(byte) || byte < 0 || byte > 255) {
          throw new TypeError('Expected one boolean or byte per face')
        }
        excluded[i] = byte
      }
    }
    return new Engine(kernel, n, zp)
  }

  /** Replace all limits. Omitted values return to their defaults. Zero permits none. */
  setLimits({maxVertices = 2_000_000, maxEdges = 4_000_000, maxLevels = 65_536}: Limits = {}): void {
    this.#kernel.set_limits(uint(maxVertices), uint(maxEdges), uint(maxLevels))
  }

  /** Compute an independent result. A single threshold yields only lines. */
  contours(z: ArrayLike<number>, levels: ArrayLike<number>, layers: Layers = 'both'): Output {
    const flags = layers === 'lines' ? 1 : layers === 'fills' ? 2 : layers === 'both' ? 3 : 0
    if (!flags) throw new ContourError(-7)
    const kernel = this.#kernel
    // A getter on z or levels must not start a nested call and move the buffers.
    if (this.#running) throw new Error('This contour engine is already running')
    this.#running = true
    try {
      if (z.length !== this.#n) throw new ContourError(-8)
      const count = uint(levels.length)
      const lp = check(kernel.levels(count))
      copy(kernel.memory.buffer, lp, count, levels)
      copy(kernel.memory.buffer, this.#zp, this.#n, z)
      const ptr = check(kernel.run(flags))
      return snapshot(kernel.memory.buffer, ptr)
    } finally {
      this.#running = false
    }
  }
}
