//! Build the active cells and march their edges for both grid and triangle input.

use super::{cross, Edge, Error, Field, Input, Limits, Points, Result, NONE};
use std::cmp::Ordering;
use std::sync::{Arc, RwLock};

// Always store a cell in counterclockwise order. edges[j] joins vertices[j]
// to the next vertex, wrapping back to the first. A triangle leaves slot 3
// unused. The fixed arrays avoid a heap allocation per cell.
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(super) struct Cell {
    vertices: [u32; 4],
    edges: [u32; 4],
}

impl Cell {
    fn vertices(&self) -> &[u32] {
        if self.vertices[3] == NONE {
            &self.vertices[..3]
        } else {
            &self.vertices
        }
    }
}

#[derive(Clone, Copy)]
struct BoundarySpan {
    first: usize,
    last: usize,
    edge: usize,
}

// Vertices, cells, the validity snapshot and each boundary triple
// (from, to, edge_id) last for the mesh. Each run replaces the crossings,
// the edge cache in hits and the per-vertex level counts in bins.
#[derive(Default)]
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(super) struct Topology {
    pub(super) vertices: Vec<super::Point>,
    pub(super) complete: bool,
    edge_count: usize,
    valid: Vec<bool>,
    cells: Vec<Cell>,
    boundary: Vec<(u32, u32, u32)>,
}

// One fixed geometry per worker family. Readers only hold the lock while
// checking the mask and cloning the snapshot. Marching never takes a lock.
pub(super) struct Shared {
    pub(super) source: Input,
    cache: RwLock<Arc<Topology>>,
    #[cfg(test)]
    builds: std::sync::atomic::AtomicUsize,
}

impl Shared {
    pub(super) fn new(source: Input, topology: Topology) -> Self {
        Self {
            source,
            cache: RwLock::new(Arc::new(topology)),
            #[cfg(test)]
            builds: std::sync::atomic::AtomicUsize::new(0),
        }
    }

    fn snapshot(&self, z: &[f64]) -> Result<Arc<Topology>> {
        {
            let current = self.cache.read().expect("topology lock poisoned");
            if current.matches(z) {
                return Ok(Arc::clone(&current));
            }
        }
        let mut current = self.cache.write().expect("topology lock poisoned");
        // A sibling may have prepared this mask while we waited.
        if !current.matches(z) {
            // Reuse allocations between frames. If another caller is still
            // using a previous mask, it keeps that immutable snapshot.
            if Arc::get_mut(&mut current).is_none() {
                *current = Arc::default();
            }
            Arc::get_mut(&mut current).unwrap().build(&self.source, z)?;
            #[cfg(test)]
            self.builds
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        Ok(Arc::clone(&current))
    }
}

#[derive(Default)]
pub(super) struct Mesh {
    pub(super) shared: Option<Arc<Shared>>,
    hits: Vec<u32>,
    pub(super) points: Points,
    // Rounded crossings can coincide with an endpoint or another threshold
    // on the same edge. Keep sparse aliases so zero-width bands can cancel.
    aliases: Vec<(u32, u32)>,
    bins: Vec<usize>,
    boundary_spans: Vec<BoundarySpan>,
    active_boundary: Vec<BoundarySpan>,
    merged_boundary: Vec<BoundarySpan>,
    boundary_cursor: usize,
    #[cfg(test)]
    boundary_visits: usize,
}

// Bucket explicit edges by their smaller vertex. A grid edge has a direct index.
struct Link {
    high: u32,
    next: u32,
}

// During construction heads[lo] starts a linked list of higher neighbors.
// A link's position is the edge ID, so the reverse traversal finds the same
// ID. direction records +1 for low to high and -1 for high to low. Equal
// and opposite contributions cancel on the interior of an oriented mesh.
// Only the compact cell and boundary records survive the build.
struct Edges {
    heads: Vec<u32>,
    links: Vec<Link>,
    direction: Vec<i8>,
    nx: u32,
    n: u32,
}

impl Edges {
    fn new(n: usize, nx: usize, faces: usize) -> Self {
        let tri = nx == 0;
        // Three incidences per triangle, typically two triangles per edge.
        // The allowance for boundary edges is only a capacity estimate.
        let count = if tri { faces * 3 / 2 + n / 10 } else { 0 };
        let mut direction = Vec::with_capacity(count);
        if !tri {
            direction.resize(3 * n, 0);
        }
        Self {
            heads: vec![NONE; if tri { n } else { 0 }],
            links: Vec::with_capacity(count),
            direction,
            nx: nx as u32,
            n: n as u32,
        }
    }

    // Assign or look up the ID of a single directed cell side. k is the
    // row-major index of a grid cell's first corner before masking.
    fn index(&mut self, a: u32, b: u32, k: u32) -> Result<u32> {
        let (lo, hi, sign) = if a < b { (a, b, 1) } else { (b, a, -1) };
        if self.nx != 0 {
            // Grid edges occupy three disjoint ranges. A horizontal side has
            // ID lo and a vertical side has ID n + lo. A cell with one masked
            // corner can have one diagonal, local to that cell, at 2*n + k.
            // This leaves some slots unused but needs no search or hashing.
            let id = if hi - lo == 1 {
                lo
            } else if hi - lo == self.nx {
                lo + self.n
            } else {
                2 * self.n + k
            };
            let d = &mut self.direction[id as usize];
            if *d == sign {
                return Err(Error::InvalidAdjacency);
            }
            *d += sign;
            return Ok(id);
        }
        // For an unstructured mesh, search only the neighbors of lo.
        // This is cheap on ordinary triangulations. A very high-valence
        // vertex can make the search expensive.
        let head = &mut self.heads[lo as usize];
        let mut id = *head;
        while id != NONE {
            let link = &self.links[id as usize];
            if link.high == hi {
                let d = &mut self.direction[id as usize];
                // A matching edge must be the second incidence, in reverse.
                // A zero here means two faces have already claimed this edge.
                if *d != -sign {
                    return Err(Error::InvalidAdjacency);
                }
                *d = 0;
                return Ok(id);
            }
            id = link.next;
        }
        let prev = *head;
        *head = self.links.len() as u32;
        self.links.push(Link {
            high: hi,
            next: prev,
        });
        self.direction.push(sign);
        Ok(*head)
    }
}

// Measure from the nearer endpoint so that rounding the two weighted
// coordinates separately cannot move a crossing beyond a short edge.
// For opposite extremes, subtracting the endpoints can overflow. The
// weighted sum remains finite in that case because the signs differ.
#[inline]
fn interpolate(a: f64, b: f64, wa: f64, wb: f64) -> f64 {
    let delta = b - a;
    if !delta.is_finite() {
        wa * a + wb * b
    } else if wb <= wa {
        a + wb * delta
    } else {
        b - wa * delta
    }
}

// Store nonoverlapping partial sums from smallest to largest. A single
// correction can itself lose the deciding term when large corners cancel.
fn compensated_sum<const N: usize>(mut values: [f64; N]) -> f64 {
    let mut len = 0;
    for i in 0..N {
        let mut x = values[i];
        let mut kept = 0;
        for j in 0..len {
            let mut y = values[j];
            if x.abs() < y.abs() {
                std::mem::swap(&mut x, &mut y);
            }
            // FastTwoSum recovers the exact rounding error when |x| >= |y|.
            let sum = x + y;
            let error = (x - sum) + y;
            if error != 0. {
                values[kept] = error;
                kept += 1;
            }
            x = sum;
        }
        values[kept] = x;
        len = kept + 1;
    }
    values[..len].iter().sum()
}

fn grid_corners(k: usize, nx: usize) -> [usize; 4] {
    [k, k + 1, k + nx + 1, k + nx]
}

// Strictly increasing axes fix the winding of every quad and every
// three-corner remnant. Bound both their signed double areas before
// skipping the general builder's per-cell checks.
fn can_build_rectilinear(input: &Input, n: usize) -> bool {
    fn steps(axis: &[f64]) -> Option<(f64, f64)> {
        let mut min = f64::INFINITY;
        let mut max: f64 = 0.;
        for pair in axis.windows(2) {
            let step = pair[1] - pair[0];
            if !step.is_finite() || step <= 0. {
                return None;
            }
            min = min.min(step);
            max = max.max(step);
        }
        Some((min, max))
    }

    // At width two a diagonal can have consecutive vertex IDs. Preserve
    // the edge numbering used by Edges::index for that case.
    let nx = input.nx;
    if nx < 3 || input.x.len() != nx || input.y.len() != n / nx {
        return false;
    }
    let (Some((xmin, xmax)), Some((ymin, ymax))) = (steps(&input.x), steps(&input.y)) else {
        return false;
    };
    xmin * ymin > 0. && (xmax * ymax * 2.).is_finite()
}

// Topology construction is independent of the levels and of all finite
// sample values. Both changing the mesh and changing its mask invalidate it.
impl Topology {
    fn matches(&self, z: &[f64]) -> bool {
        self.complete
            && self.valid.len() == z.len()
            && self.valid.iter().zip(z).all(|(&ok, v)| ok == v.is_finite())
    }

    fn build(&mut self, input: &Input, z: &[f64]) -> Result<()> {
        self.complete = false;
        let n = z.len();
        self.valid.clear();
        self.valid.extend(z.iter().map(|v| v.is_finite()));
        self.vertices.clear();
        self.vertices.reserve(n);
        self.cells.clear();
        self.boundary.clear();
        self.edge_count = if can_build_rectilinear(input, n) {
            self.build_rectilinear(input);
            3 * n
        } else {
            self.build_general(input)?
        };
        self.complete = true;
        Ok(())
    }

    // Generate cells and directed boundaries together in row-major order.
    // The grid edge IDs are the same as in Edges::index, but no direction
    // array or second pass over the cells is needed.
    fn build_rectilinear(&mut self, input: &Input) {
        let (nx, ny) = (input.nx, input.y.len());
        let n = self.valid.len();
        for &y in &input.y {
            self.vertices.extend(input.x.iter().map(|&x| [x, y]));
        }
        self.cells.reserve(n);
        let valid = &self.valid;
        for j in 0..ny - 1 {
            for i in 0..nx - 1 {
                let k = j * nx + i;
                let corners = grid_corners(k, nx);
                let active = corners.map(|v| valid[v]);
                let vertices = corners.map(|v| v as u32);
                let edges = [k, n + k + 1, k + nx, n + k].map(|e| e as u32);
                // Across a side with two valid endpoints, the neighboring
                // cell exists if it has at least one more valid corner.
                let exposed = [
                    j == 0 || !(valid[k - nx] || valid[k - nx + 1]),
                    i + 2 == nx || !(valid[k + 2] || valid[k + nx + 2]),
                    j + 2 == ny || !(valid[k + 2 * nx] || valid[k + 2 * nx + 1]),
                    i == 0 || !(valid[k - 1] || valid[k + nx - 1]),
                ];
                if active == [true; 4] {
                    self.cells.push(Cell { vertices, edges });
                    if exposed == [false; 4] {
                        continue;
                    }
                    for a in 0..4 {
                        if exposed[a] {
                            self.boundary
                                .push((vertices[a], vertices[(a + 1) % 4], edges[a]));
                        }
                    }
                } else if active.iter().filter(|&&ok| ok).count() == 3 {
                    // The side that skips the missing corner is a diagonal
                    // unique to this cell and always on the boundary.
                    let mut cell = Cell {
                        vertices: [NONE; 4],
                        edges: [NONE; 4],
                    };
                    let mut pos = 0;
                    for a in 0..4 {
                        if !active[a] {
                            continue;
                        }
                        let diagonal = !active[(a + 1) % 4];
                        let b = (a + 1 + usize::from(diagonal)) % 4;
                        let edge = if diagonal {
                            (2 * n + k) as u32
                        } else {
                            edges[a]
                        };
                        if diagonal || exposed[a] {
                            self.boundary.push((vertices[a], vertices[b], edge));
                        }
                        cell.vertices[pos] = vertices[a];
                        cell.edges[pos] = edge;
                        pos += 1;
                    }
                    self.cells.push(cell);
                }
            }
        }
    }

    fn build_general(&mut self, input: &Input) -> Result<usize> {
        let n = self.valid.len();
        let nx = input.nx;
        // Expand grid axes only once. On a triangle mesh both coordinate
        // vectors have length n, so neither expression divides by nx = 0.
        for i in 0..n {
            let x = if input.x.len() == n {
                input.x[i]
            } else {
                input.x[i % nx]
            };
            let y = if input.y.len() == n {
                input.y[i]
            } else {
                input.y[i / nx]
            };
            if !x.is_finite() || !y.is_finite() {
                return Err(Error::NonFiniteCoordinate);
            }
            self.vertices.push([x, y]);
        }
        self.cells.reserve(if input.is_grid() {
            n
        } else {
            input.faces.len()
        });
        let mut edges = Edges::new(n, nx, input.faces.len());

        // Determine winding in data coordinates. This also covers reversed
        // grid axes and input triangles whose vertex order is inconsistent.
        // Splitting the area sum along a diagonal is only an orientation test.
        // A four-corner cell still goes through marching squares.
        let mut add = |mut v: [u32; 4], size: usize, k: u32| -> Result<()> {
            let [a, b, c, d] = v.map(|j| j as usize);
            let p = &self.vertices;
            let mut area = cross(p[a], p[b], p[c]);
            if size == 4 {
                area += cross(p[a], p[c], p[d]);
            }
            if area == 0. && size == 3 && input.is_grid() {
                return Ok(());
            }
            if area == 0. || !area.is_finite() {
                return Err(Error::DegenerateCell);
            }
            if area < 0. {
                v[..size].reverse();
            }
            let mut edge_ids = [NONE; 4];
            for i in 0..size {
                let next = if i + 1 == size { 0 } else { i + 1 };
                edge_ids[i] = edges.index(v[i], v[next], k)?;
            }
            self.cells.push(Cell {
                vertices: v,
                edges: edge_ids,
            });
            Ok(())
        };
        if input.is_grid() {
            let ny = n / nx;
            // Visit the four corners cyclically. With one missing sample the
            // other three remain a valid triangle. Two or fewer surviving
            // corners cannot enclose any part of this cell.
            for j in 0..ny - 1 {
                for i in 0..nx - 1 {
                    let k = j * nx + i;
                    let mut v = [NONE; 4];
                    let mut size = 0;
                    for idx in grid_corners(k, nx) {
                        if self.valid[idx] {
                            v[size] = idx as u32;
                            size += 1;
                        }
                    }
                    if size >= 3 {
                        add(v, size, k as u32)?;
                    }
                }
            }
        } else {
            // Validate indices even on excluded faces. Skipping an explicit
            // face never creates a replacement triangle across the gap.
            for (i, &[a, b, c]) in input.faces.iter().enumerate() {
                if a.max(b).max(c) as usize >= n {
                    return Err(Error::InvalidVertexIndex);
                }
                if input.mask[i] == 0
                    && self.valid[a as usize]
                    && self.valid[b as usize]
                    && self.valid[c as usize]
                {
                    add([a, b, c, NONE], 3, 0)?;
                }
            }
        }

        // A side seen once has the domain to its left. This produces
        // counterclockwise outer boundaries and clockwise hole boundaries
        // without needing to distinguish holes from the outside here.
        for cell in &self.cells {
            let v = cell.vertices();
            for (i, &a) in v.iter().enumerate() {
                let e = cell.edges[i];
                if edges.direction[e as usize] != 0 {
                    self.boundary.push((a, v[(i + 1) % v.len()], e));
                }
            }
        }
        Ok(edges.direction.len())
    }
}

impl Mesh {
    #[cfg(test)]
    fn build(&mut self, input: &Input) -> Result<()> {
        self.invalidate();
        self.prepare(input, &input.z)
    }

    #[cfg(any(all(target_arch = "wasm32", feature = "wasm-abi"), test))]
    pub(super) fn invalidate(&mut self) {
        self.points.local.complete = false;
    }

    // Serial engines keep the topology between calls. A forked worker
    // installs a snapshot only for the duration of the extraction.
    pub(super) fn prepare(&mut self, input: &Input, z: &[f64]) -> Result<()> {
        if let Some(shared) = &self.shared {
            self.points.snapshot = Some(shared.snapshot(z)?);
        } else if !self.points.local.matches(z) {
            self.points.local.build(input, z)?;
        }
        self.hits.resize(self.points.topology().edge_count, 0);
        Ok(())
    }

    // Interpolation uses the mesh edge ID and level index as its key. For
    // example, if the endpoint bins are 2 and 5, this edge crosses levels
    // 2, 3 and 4. The first request stores all three coordinates in one run.
    // Later requests use base + (i - 2), regardless of edge direction.
    // Reserve consecutive IDs for all crossings of one edge. Exact hits share
    // the original vertex ID even when several incident edges cross a level.
    #[inline]
    fn hit(&mut self, field: &Field<'_>, a: u32, b: u32, e: u32, i: usize) -> u32 {
        let mut za = field.z[a as usize];
        let mut zb = field.z[b as usize];
        if za == field.levels[i] {
            return a;
        }
        if zb == field.levels[i] {
            return b;
        }
        let lo = self.bins[a as usize].min(self.bins[b as usize]);
        // A generated ID follows every original vertex, so zero is safe as
        // an empty cache entry. An exact endpoint may leave an unused slot in
        // the run. Keeping the slot makes the index formula uniform.
        let base = &mut self.hits[e as usize];
        if *base == 0 {
            *base = self.points.len() as u32;
            let hi = self.bins[a as usize].max(self.bins[b as usize]);
            let p = self.points.topology().vertices[a as usize];
            let q = self.points.topology().vertices[b as usize];
            // Opposite extreme values can overflow in zb - za. Halving all
            // three values first preserves their ratios. Calculate both weights
            // directly to retain small contributions near an endpoint.
            let scale = if za.abs().max(zb.abs()) > f64::MAX / 2. {
                0.5
            } else {
                1.
            };
            za *= scale;
            zb *= scale;
            let mut previous = None;
            for &h in &field.levels[lo..hi] {
                let wa = (zb - h * scale) / (zb - za);
                let wb = (h * scale - za) / (zb - za);
                let point = [
                    interpolate(p[0], q[0], wa, wb),
                    interpolate(p[1], q[1], wa, wb),
                ];
                let id = self.points.len() as u32;
                let canonical = if point == p {
                    a
                } else if point == q {
                    b
                } else if let Some((_, canonical)) = previous.filter(|&(last, _)| last == point) {
                    canonical
                } else {
                    id
                };
                if canonical != id {
                    self.aliases.push((id, canonical));
                }
                previous = Some((point, canonical));
                self.points.crossings.push(point);
            }
        }
        let id = *base + (i - lo) as u32;
        self.aliases
            .binary_search_by_key(&id, |&(generated, _)| generated)
            .map_or(id, |index| self.aliases[index].1)
    }

    // One pass supplies both isolines and the boundaries of adjacent bands.
    // Marching squares, Maple (2003) https://doi.org/10.1109/GMAG.2003.1219671
    // Triangular meshes, Buys et al. (1991) https://doi.org/10.1016/0098-3004(91)90087-T
    pub(super) fn march(
        &mut self,
        field: &Field<'_>,
        cuts: &mut [Vec<Edge>],
        remaining: &mut Limits,
    ) -> Result<()> {
        #[cfg(test)]
        {
            self.boundary_visits = 0;
        }
        self.points.crossings.clear();
        self.aliases.clear();

        // For a sample z, bin(z) is the number of thresholds strictly below z.
        // Thus bin(z) > i is equivalent to z > levels[i]. A binary search per
        // sample replaces a search at every corner of every incident cell.
        self.bins.clear();
        self.bins.extend(
            field
                .z
                .iter()
                .map(|z| field.levels.partition_point(|h| h < z)),
        );
        self.hits.fill(0);
        for index in 0..self.points.topology().cells.len() {
            let cell = &self.points.topology().cells[index];
            // Read each bin once for both the limit check and the crossings.
            // Repeat the first corner of a triangle so the fourth side has
            // equal bins and never uses the missing edge ID.
            let mut v = cell.vertices;
            if v[3] == NONE {
                v[3] = v[0];
            }
            // Separate checked reads avoid extra stack traffic in Wasmtime's cell loop.
            #[cfg(target_arch = "wasm32")]
            let bins = {
                let [a, b, c, d] = v.map(|i| i as usize);
                [self.bins[a], self.bins[b], self.bins[c], self.bins[d]]
            };
            #[cfg(not(target_arch = "wasm32"))]
            let bins = v.map(|i| self.bins[i as usize]);
            let low = *bins.iter().min().unwrap();
            let high = *bins.iter().max().unwrap();
            // Only indices in [low, high) can separate two vertices of this
            // cell. Most cells in a smooth field cross no contour at all.
            if low == high {
                continue;
            }
            // Reserve one segment per level before hit can cache crossings
            // for the entire range. A four-hit saddle needs one more.
            remaining.take_edges(high - low)?;
            let edges = cell.edges;
            for (offset, cut) in cuts[low..high].iter_mut().enumerate() {
                let i = low + offset;
                let mut hits = [0; 4];
                let mut count = 0;
                for a in 0..4 {
                    let b = (a + 1) % 4;
                    if (bins[a] > i) != (bins[b] > i) {
                        hits[count] = self.hit(field, v[a], v[b], edges[a], i);
                        count += 1;
                    }
                }
                // Crossings alternate between falling and rising as we walk
                // the cell boundary. Rotate to put a falling crossing first.
                // Joining falling to rising puts the higher side on the left.
                if bins[0] <= i {
                    hits[..count].rotate_left(1);
                }
                let [a, b, c, d] = hits;
                // Both edges can hit the same original vertex. A zero-length
                // segment would create a spurious self-loop when tracing.
                let mut connect = |p, q| {
                    if p != q {
                        cut.push((p, q));
                    }
                };
                // A cut triangle has two hits. In a quad with four hits, connect
                // the high regions only if the corner mean exceeds the level.
                // Include -4h in the compensated sum. Subtracting h at each
                // corner can round away the level or turn a tie into a gap.
                // Scale before multiplying by four to keep extreme values finite.
                // See ContourPy
                // https://contourpy.readthedocs.io/en/latest/description.html#overview
                // A bilinear saddle test can pair differently (Nielson and Hamann,
                // https://doi.org/10.1109/VISUAL.1991.175782).
                if count == 2 {
                    connect(a, b);
                    continue;
                }
                remaining.take_edges(1)?;
                let h = field.levels[i];
                let scale = if v
                    .iter()
                    .any(|&idx| field.z[idx as usize].abs() > f64::MAX / 8.)
                    || h.abs() > f64::MAX / 8.
                {
                    0.125
                } else {
                    1.
                };
                let [a0, a1, a2, a3] = v.map(|idx| field.z[idx as usize] * scale);
                let above = compensated_sum([a0, a1, a2, a3, -4. * scale * h]) > 0.;
                if above {
                    connect(a, b);
                    connect(c, d);
                } else {
                    connect(a, d);
                    connect(c, b);
                }
            }
        }
        Ok(())
    }

    // Sweep only domain edges whose endpoint bins meet the current interval.
    // Spans stay compact even when one edge crosses many thresholds.
    pub(super) fn prepare_bands(&mut self, levels: usize) {
        self.boundary_spans.clear();
        self.active_boundary.clear();
        self.merged_boundary.clear();
        self.boundary_cursor = 0;
        for (edge, &(a, b, _)) in self.points.topology().boundary.iter().enumerate() {
            let a = self.bins[a as usize];
            let b = self.bins[b as usize];
            let first = a.min(b).max(1);
            let last = a.max(b).min(levels - 1);
            if first <= last {
                self.boundary_spans.push(BoundarySpan { first, last, edge });
            }
        }
        self.boundary_spans
            .sort_unstable_by_key(|span| (span.first, span.edge));
    }

    // New spans for one interval are already in boundary order. Merge them
    // with retained spans so clipping keeps its original deterministic order.
    fn advance_band(&mut self, i: usize) {
        self.active_boundary.retain(|span| span.last >= i);
        let start = self.boundary_cursor;
        while self.boundary_cursor < self.boundary_spans.len()
            && self.boundary_spans[self.boundary_cursor].first <= i
        {
            self.boundary_cursor += 1;
        }
        if start == self.boundary_cursor {
            return;
        }
        let mut old = 0;
        let mut new = start;
        self.merged_boundary.clear();
        while old < self.active_boundary.len() && new < self.boundary_cursor {
            let span = if self.active_boundary[old].edge < self.boundary_spans[new].edge {
                old += 1;
                self.active_boundary[old - 1]
            } else {
                new += 1;
                self.boundary_spans[new - 1]
            };
            self.merged_boundary.push(span);
        }
        self.merged_boundary
            .extend_from_slice(&self.active_boundary[old..]);
        self.merged_boundary
            .extend_from_slice(&self.boundary_spans[new..self.boundary_cursor]);
        std::mem::swap(&mut self.active_boundary, &mut self.merged_boundary);
    }

    // Construct the oriented outline of levels[i-1] < z <= levels[i].
    // Those vertices have bin i. The low contour already has the band on
    // its left. The high contour must be reversed to do the same.
    pub(super) fn band(
        &mut self,
        field: &Field<'_>,
        cuts: &[Vec<Edge>],
        i: usize,
        outline: &mut Vec<Edge>,
        remaining: &mut Limits,
    ) -> Result<()> {
        self.advance_band(i);
        outline.clear();
        outline.extend_from_slice(&cuts[i - 1]);
        outline.extend(cuts[i].iter().map(|&(a, b)| (b, a)));
        // An isoline may end at the edge of the domain or at a masked
        // region. Clip those domain edges to close the band. This also
        // covers a constant field where no isoline exists anywhere.
        for j in 0..self.active_boundary.len() {
            #[cfg(test)]
            {
                self.boundary_visits += 1;
            }
            let (from, to, edge_id) = self.points.topology().boundary[self.active_boundary[j].edge];
            let from_bin = self.bins[from as usize];
            let to_bin = self.bins[to as usize];
            // Keep an endpoint inside the band. Otherwise move it to
            // the lower or upper crossing of this very edge. Both ends
            // can move if the edge crosses the entire band.
            let mut clip = |vertex, bin: usize| match bin.cmp(&i) {
                Ordering::Less => self.hit(field, from, to, edge_id, i - 1),
                Ordering::Greater => self.hit(field, from, to, edge_id, i),
                Ordering::Equal => vertex,
            };
            let start = clip(from, from_bin);
            let end = clip(to, to_bin);
            if start != end {
                remaining.take_edges(1)?;
                outline.push((start, end));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod build_tests;
#[cfg(test)]
mod march_tests;
#[cfg(test)]
mod shared_tests;
