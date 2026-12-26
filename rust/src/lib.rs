//! Extract contour lines and filled bands from grids and explicit triangles.
//!
//! Start with [`Engine::grid`] or [`Engine::triangulation`]. [`Engine::contours`]
//! returns a borrowed [`Output`] with ordered paths and polygons. Both mesh
//! types share the same coordinate buffers and offset conventions.
//! The input determines connectivity. No triangulation or resampling is performed.
#![doc = include_str!("../docs/API.md")]
#![warn(missing_docs)]
#![cfg_attr(not(target_arch = "wasm32"), forbid(unsafe_code))]
#![cfg_attr(target_arch = "wasm32", deny(unsafe_code))]

// Read Engine::extract for the main loop. The stages are
//
// 1. Topology::build assigns a stable ID to each edge and finds the domain boundary.
//    Reuse this topology while coordinates, connectivity and validity stay fixed.
// 2. Mesh::march collects directed segments at each requested level. Neighboring
//    cells refer to their shared crossing by the same integer point ID.
// 3. Trace::lines joins segments into strokes. Mesh::band also uses those
//    segments to enclose each interval, adding parts of the domain boundary.
// 4. polygons assigns clockwise holes to counterclockwise exteriors. The engine
//    packs the result into the flat arrays in Output for the host adapters.
//
// Two conventions connect these stages. A sample exactly on a threshold belongs
// to the lower band, so intervals are lower < z <= upper. And a directed stroke
// has higher values on its left. That makes the stroke a usable lower boundary
// for one filled band and, in reverse, the upper boundary for its neighbor.
//
// The kernel uses u32 indices and f64 arithmetic. Only the WebAssembly adapter
// exposes 32-bit addresses. Shape checks and per-call limits bound allocations,
// but callers must provide enough memory and a planar mesh without overlaps.

#[forbid(unsafe_code)]
mod error;
#[forbid(unsafe_code)]
mod mesh;
#[forbid(unsafe_code)]
mod polygon;
#[forbid(unsafe_code)]
mod trace;

pub use error::{Error, Result};
use mesh::{Mesh, Shared, Topology};
use polygon::polygons;
use std::fmt;
use std::sync::Arc;
use trace::Trace;

/// A coordinate pair in the supplied coordinate system, in x, y order.
pub type Point = [f64; 2];

/// Geometry to extract with [`Engine::contours`].
///
/// Only the WebAssembly interface takes numeric flags.
///
/// ```compile_fail,E0308
/// # use contour::Engine;
/// # let mut grid = Engine::grid(2, 2, vec![0., 1.], vec![0., 1.]).unwrap();
/// grid.contours(&[0., 1., 0., 1.], &[0.5], 1);
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Layers {
    /// Isolines at each threshold.
    Lines,
    /// Filled bands between consecutive thresholds. Requires at least two.
    Fills,
    /// Both layers, sharing edge crossings. One threshold yields just lines.
    Both,
}

// Paths carry point IDs until the final copy. Two disconnected faces can
// share a coordinate without sharing a vertex. Rounding positions to join
// segments would silently connect such faces.
type Edge = (u32, u32);
type Path = Vec<u32>;

// Point IDs start with the mesh vertices, followed by this run's crossings.
// Grow the crossings separately so the first one never reallocates the mesh.
#[derive(Default)]
struct Points {
    // Keep a serial engine allocation-free until its first valid request.
    // Only a forked worker needs a reference to a shared snapshot.
    local: Topology,
    snapshot: Option<Arc<Topology>>,
    crossings: Vec<Point>,
}

impl Points {
    fn topology(&self) -> &Topology {
        self.snapshot.as_deref().unwrap_or(&self.local)
    }

    fn len(&self) -> usize {
        self.topology().vertices.len() + self.crossings.len()
    }
}

impl std::ops::Index<u32> for Points {
    type Output = Point;

    fn index(&self, id: u32) -> &Point {
        let i = id as usize;
        let vertices = &self.topology().vertices;
        if i < vertices.len() {
            &vertices[i]
        } else {
            &self.crossings[i - vertices.len()]
        }
    }
}

// Zero is a valid vertex and edge ID. An unused slot needs its own sentinel.
const NONE: u32 = u32::MAX;

/// Inclusive per-call limits for [`Engine::contours`]. Zero permits none.
/// These bound geometry growth independently of the size of the input mesh.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Total points in lines and fills, including repeated closing points.
    pub max_vertices: usize,
    /// Candidate segments across all levels, plus nonempty domain edges in bands.
    /// Exact contacts count even if discarded. Reusing a cut in a band is free.
    pub max_edges: usize,
    /// Number of thresholds, including those with empty output.
    pub max_levels: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_vertices: 2_000_000,
            max_edges: 4_000_000,
            max_levels: 65_536,
        }
    }
}

impl Limits {
    fn check_levels(&self, n: usize) -> Result<()> {
        // Each threshold needs a Vec in the list of cuts, even if empty.
        if n > isize::MAX as usize / size_of::<Vec<Edge>>() {
            return Err(Error::InvalidShape);
        }
        if n > self.max_levels {
            return Err(Error::LevelLimit);
        }
        Ok(())
    }

    fn take_edges(&mut self, n: usize) -> Result<()> {
        self.max_edges = self.max_edges.checked_sub(n).ok_or(Error::EdgeLimit)?;
        Ok(())
    }

    fn take_vertices(&mut self, n: usize) -> Result<()> {
        self.max_vertices = self.max_vertices.checked_sub(n).ok_or(Error::VertexLimit)?;
        Ok(())
    }
}

// The host writes these vectors directly through linear memory. A grid uses
// row-major samples and either one axis per dimension or full x and y matrices.
// A triangle mesh uses one x, y and z per vertex and three indices per face.
// The mask is per face. A non-finite z instead invalidates a vertex.
#[derive(Default)]
struct Input {
    nx: usize,
    x: Vec<f64>,
    y: Vec<f64>,
    faces: Vec<[u32; 3]>,
    mask: Vec<u8>,
    // Only the raw ABI and its test fixtures own the field buffers.
    #[cfg(any(all(target_arch = "wasm32", feature = "wasm-abi"), test))]
    z: Vec<f64>,
    #[cfg(any(all(target_arch = "wasm32", feature = "wasm-abi"), test))]
    levels: Vec<f64>,
}

struct Field<'a> {
    z: &'a [f64],
    levels: &'a [f64],
}

impl Input {
    fn is_grid(&self) -> bool {
        // The binary interface reserves a zero row width for explicit triangles.
        self.nx != 0
    }
}

// Twice the signed area of a triangle. Positive means counterclockwise.
fn cross([x, y]: Point, [u, v]: Point, [a, b]: Point) -> f64 {
    (u - x) * (b - y) - (v - y) * (a - x)
}

/// The two nested geometry types use flat coordinate buffers and prefix
/// offsets. Every offset is measured in elements of the next inner array.
///
/// - levels → paths → lines (coordinate pairs)
/// - bands → polygons → rings → fills (coordinate pairs)
///
/// For example, paths = [0, 3, 8] describes strokes of three and five
/// points. levels = [0, 2, 2] assigns both strokes to the first level and
/// keeps an empty second level. Empty rows keep indexes aligned with the requested levels.
#[derive(Clone, Default, PartialEq)]
pub struct Output {
    /// Concatenated isoline vertices. A closed path repeats the first point.
    pub lines: Vec<Point>,
    /// Start offsets of individual paths into [`Self::lines`], with a final end offset.
    pub paths: Vec<u32>,
    /// Offsets into [`Self::paths`], one span per threshold when lines are requested.
    /// Otherwise contains only a zero.
    pub levels: Vec<u32>,
    /// Concatenated ring vertices, including the closing point of each ring.
    pub fills: Vec<Point>,
    /// Offsets into [`Self::fills`], one span per ring.
    pub rings: Vec<u32>,
    /// Offsets into [`Self::rings`]. Each polygon starts with an exterior followed by holes.
    pub polygons: Vec<u32>,
    /// Offsets into [`Self::polygons`], one span per interval when fills are requested.
    /// Otherwise contains only a zero.
    pub bands: Vec<u32>,
}

impl fmt::Debug for Output {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // A default output has no offsets yet. Otherwise the last offset is the end.
        let count = |offsets: &[u32]| offsets.len().saturating_sub(1);
        f.debug_struct("Output")
            .field("levels", &count(&self.levels))
            .field("paths", &count(&self.paths))
            .field("line_points", &self.lines.len())
            .field("bands", &count(&self.bands))
            .field("polygons", &count(&self.polygons))
            .field("rings", &count(&self.rings))
            .field("fill_points", &self.fills.len())
            .finish()
    }
}

impl Output {
    fn clear(&mut self) {
        self.lines.clear();
        self.fills.clear();
        for offsets in [
            &mut self.paths,
            &mut self.levels,
            &mut self.rings,
            &mut self.polygons,
            &mut self.bands,
        ] {
            offsets.clear();
            offsets.push(0);
        }
    }
}

/// A fixed mesh with reusable topology and scratch storage for successive fields.
///
/// Start with [`Self::grid`] or [`Self::triangulation`]. Drop the engine to free
/// its private buffers. Engines created with [`Self::fork`] share the mesh
/// until the last one is dropped.
#[derive(Default)]
pub struct Engine {
    sample_count: usize,
    limits: Limits,
    input: Input,
    mesh: Mesh,
    trace: Trace,
    cuts: Vec<Vec<Edge>>,
    outline: Vec<Edge>,
    output: Output,
    #[cfg(any(all(target_arch = "wasm32", feature = "wasm-abi"), test))]
    descriptor: [u32; 14],
}

impl fmt::Debug for Engine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut debug = f.debug_struct("Engine");
        let vertices = self.sample_count;
        let source = self
            .mesh
            .shared
            .as_ref()
            .map_or(&self.input, |shared| &shared.source);
        if source.is_grid() {
            debug.field("columns", &source.nx);
            debug.field("rows", &(vertices / source.nx));
        } else {
            debug.field("triangles", &source.faces.len());
        }
        debug
            .field("vertices", &vertices)
            .field("limits", &self.limits)
            .finish_non_exhaustive()
    }
}

impl Engine {
    /// Replace the limits for subsequent calls, including retries after an error.
    /// Use [`Limits::default`] to restore the defaults. Existing allocations are retained.
    pub fn set_limits(&mut self, limits: Limits) {
        self.limits = limits;
    }

    #[cfg(any(all(target_arch = "wasm32", feature = "wasm-abi"), test))]
    fn compute(&mut self, layers: Layers) -> Result<()> {
        // Lend the host buffers to the same path as native calls. Moving
        // the Vec headers preserves the addresses returned by setup and levels.
        let z = std::mem::take(&mut self.input.z);
        let levels = std::mem::take(&mut self.input.levels);
        self.sample_count = z.len();
        let result = self.contours(&z, &levels, layers).map(|_| ());
        self.input.z = z;
        self.input.levels = levels;
        result
    }

    fn extract(&mut self, field: Field<'_>, layers: Layers) -> Result<()> {
        let levels = field.levels;
        let mut remaining = self.limits;
        // The two result layers are independent. A single level can yield
        // a line but cannot enclose a band. Infinite outer thresholds work
        // as open-ended limits because all active samples are finite.
        let lines = layers != Layers::Fills;
        let fills = layers != Layers::Lines && levels.len() > 1;
        self.cuts.resize_with(levels.len(), Vec::new);
        for cut in &mut self.cuts {
            cut.clear();
        }
        // Point IDs and output offsets are u32 even on 64-bit hosts. Each
        // cell crossing can cache at most four points, one on each side.
        let max_points = (NONE as usize).min(isize::MAX as usize / size_of::<Point>());
        remaining.max_edges = remaining.max_edges.min((max_points - field.z.len()) / 4);
        remaining.max_vertices = remaining.max_vertices.min(max_points);
        self.mesh.march(&field, &mut self.cuts, &mut remaining)?;
        if fills {
            self.mesh.prepare_bands(levels.len());
        }
        let o = &mut self.output;
        o.clear();
        for i in 0..levels.len() {
            if lines {
                for path in self.trace.lines(self.mesh.points.len(), &self.cuts[i]) {
                    remaining.take_vertices(path.len())?;
                    o.lines.extend(path.iter().map(|&j| self.mesh.points[j]));
                    o.paths.push(o.lines.len() as u32);
                }
                o.levels.push(o.paths.len() as u32 - 1);
            }
            if fills && i > 0 {
                self.mesh
                    .band(&field, &self.cuts, i, &mut self.outline, &mut remaining)?;
                if !self.outline.is_empty() {
                    let points = &self.mesh.points;
                    let rings = self.trace.rings(points, &self.outline)?;
                    for shell in polygons(points, rings)? {
                        for ring in shell.rings {
                            remaining.take_vertices(ring.len())?;
                            o.fills.extend(ring.iter().map(|&j| points[j]));
                            o.rings.push(o.fills.len() as u32);
                        }
                        o.polygons.push(o.rings.len() as u32 - 1);
                    }
                }
                o.bands.push(o.polygons.len() as u32 - 1);
            }
        }
        Ok(())
    }
}

fn valid_shape(n: usize, nx: usize, nt: usize, lx: usize, ly: usize) -> bool {
    // Three edge IDs per vertex on grids or per face on triangle meshes.
    // Reject impossible buffer lengths before reserving linear memory.
    let cells = if nx == 0 { nt } else { n };
    if n > i32::MAX as usize / 16
        || nt > i32::MAX as usize / 12
        || cells > isize::MAX as usize / size_of::<mesh::Cell>()
    {
        return false;
    }
    if nx == 0 {
        lx == n && ly == n
    } else {
        nx >= 2
            && nt == 0
            && n.is_multiple_of(nx)
            && n / nx >= 2
            && (lx == nx || lx == n)
            && (ly == n / nx || ly == n)
    }
}

impl Engine {
    /// Create a grid of `nx` columns and `ny` rows. Both dimensions must be at least two.
    /// Each coordinate array can independently be an axis or a flattened row-major matrix.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidShape`] for invalid dimensions or coordinate lengths.
    pub fn grid(nx: usize, ny: usize, x: Vec<f64>, y: Vec<f64>) -> Result<Self> {
        let n = nx.checked_mul(ny).ok_or(Error::InvalidShape)?;
        if nx == 0 || !valid_shape(n, nx, 0, x.len(), y.len()) {
            return Err(Error::InvalidShape);
        }
        Ok(Self {
            sample_count: n,
            input: Input {
                nx,
                x,
                y,
                ..Input::default()
            },
            ..Self::default()
        })
    }

    /// Use only the supplied zero-based faces. A nonzero mask byte excludes that face.
    /// Face orientation can vary. Vertices on shared edges must have matching indices.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidShape`] if lengths disagree or exceed the index limits. Face
    /// indices and cell geometry are checked on the first extraction.
    pub fn triangulation(
        x: Vec<f64>,
        y: Vec<f64>,
        faces: Vec<[u32; 3]>,
        mask: Option<Vec<u8>>,
    ) -> Result<Self> {
        let n = x.len();
        if !valid_shape(n, 0, faces.len(), n, y.len())
            || mask.as_ref().is_some_and(|m| m.len() != faces.len())
        {
            return Err(Error::InvalidShape);
        }
        let mask = mask.unwrap_or_else(|| vec![0; faces.len()]);
        Ok(Self {
            sample_count: n,
            input: Input {
                x,
                y,
                faces,
                mask,
                ..Input::default()
            },
            ..Self::default()
        })
    }

    /// Make another engine for the same grid or triangulation.
    ///
    /// The two engines share the coordinates, connectivity, face mask and
    /// most recently prepared topology. Each owns its scratch buffers and
    /// output. The new engine starts with a copy of the current limits.
    ///
    /// Use the engines on separate threads to process different fields or
    /// ranges of levels. This method does not start threads. Changing which
    /// samples are finite rebuilds the topology. Overlapping calls with
    /// different masks can temporarily hold more than one topology.
    ///
    /// ```
    /// use contour::{Engine, Layers};
    ///
    /// let mut grid = Engine::grid(3, 2, vec![0., 1., 2.], vec![0., 1.])?;
    /// let mut other = grid.fork();
    /// let z = [0., 1., 2., 0., 1., 2.];
    /// std::thread::scope(|scope| -> contour::Result<()> {
    ///     let left = scope.spawn(|| grid.contours(&z, &[0.5], Layers::Lines));
    ///     let right = other.contours(&z, &[1.5], Layers::Lines)?;
    ///     assert_eq!(left.join().unwrap()?.lines[0][0], 0.5);
    ///     assert_eq!(right.lines[0][0], 1.5);
    ///     Ok(())
    /// })?;
    /// # Ok::<(), contour::Error>(())
    /// ```
    pub fn fork(&mut self) -> Self {
        let shared = self.mesh.shared.get_or_insert_with(|| {
            let source = std::mem::take(&mut self.input);
            let topology = std::mem::take(&mut self.mesh.points.local);
            Arc::new(Shared::new(source, topology))
        });
        let mut worker = Self {
            sample_count: self.sample_count,
            limits: self.limits,
            ..Self::default()
        };
        worker.mesh.shared = Some(Arc::clone(shared));
        worker
    }

    /// Reuse the topology and output buffers for another field on this mesh.
    /// Supply one scalar per vertex and strictly increasing levels.
    /// Both slices are borrowed for this call only. Engines created with
    /// [`Self::fork`] can read the same field concurrently without copying it.
    /// With one level, [`Layers::Both`] produces only isolines.
    /// The output borrows this engine. Clone the output or any buffers needed
    /// beyond the next call.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidLevels`] for invalid levels or layers and
    /// [`Error::InvalidShape`] for a sample count mismatch. See [`Error`] for
    /// mesh, tracing and resource limit failures.
    pub fn contours(&mut self, z: &[f64], levels: &[f64], layers: Layers) -> Result<&Output> {
        if self.sample_count != z.len() {
            return Err(Error::InvalidShape);
        }
        self.limits.check_levels(levels.len())?;
        if levels.is_empty()
            || levels.iter().any(|v| v.is_nan())
            || levels.windows(2).any(|p| p[0] >= p[1])
            || (layers == Layers::Fills && levels.len() < 2)
        {
            return Err(Error::InvalidLevels);
        }
        self.mesh.prepare(&self.input, z)?;
        let result = self.extract(Field { z, levels }, layers);
        // Even on a limit or tracing error, release the shared snapshot so
        // the next change in validity can reuse its buffers.
        self.mesh.points.snapshot = None;
        result?;
        Ok(&self.output)
    }
}

#[cfg(any(all(target_arch = "wasm32", feature = "wasm-abi"), test))]
mod wasm;

#[cfg(test)]
mod tests;

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
mod readme {}
