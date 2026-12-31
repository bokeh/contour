//! Classify band rings by winding and assign each hole to its innermost shell.

use super::{cross, Error, Path, Point, Points, Result};

// A shell starts with its exterior. Its bounding box rejects unrelated
// holes cheaply, important for a level with many disconnected islands.
pub(super) struct Shell {
    area: f64,
    pub(super) rings: Vec<Path>,
    bounds: [f64; 4],
}

// Count crossings of a ray to the right. A half-open y test keeps
// a shared vertex from counting twice and skips horizontal edges.
fn crosses([a, b]: Point, [c, d]: Point, [x, y]: Point) -> bool {
    (b > y) != (d > y) && x < (c - a) * (y - b) / (d - b) + a
}

impl Shell {
    fn contains(&self, points: &Points, x: f64, y: f64) -> bool {
        let [xmin, ymin, xmax, ymax] = self.bounds;
        if x < xmin || x > xmax || y < ymin || y > ymax {
            return false;
        }
        let mut inside = false;
        for e in self.rings[0].windows(2) {
            inside ^= crosses(points[e[0]], points[e[1]], [x, y]);
        }
        inside
    }
}

fn probe(points: &Points, hole: &[u32]) -> Option<Point> {
    // A midpoint can round onto the shell in just one coordinate, even
    // when it differs from both endpoints. Try another edge in that case.
    for edge in hole.windows(2) {
        let a = points[edge[0]];
        let b = points[edge[1]];
        let mid = [a[0].midpoint(b[0]), a[1].midpoint(b[1])];
        if (0..2).all(|k| a[k] == b[k] || (mid[k] != a[k] && mid[k] != b[k])) {
            return Some(mid);
        }
    }
    None
}

// On sloping edges the ray intersection itself can round onto the
// midpoint. Check original ring vertices before reporting an orphan.
// Two must agree because one can be a point of contact. Limit the
// retries even for large rings without a valid parent.
fn retry_parent(points: &Points, shells: &[Shell], hole: &[u32]) -> Option<usize> {
    let vertices = &hole[..hole.len() - 1];
    shells.iter().position(|shell| {
        vertices
            .iter()
            .take(4)
            .filter(|&&i| {
                let [x, y] = points[i];
                shell.contains(points, x, y)
            })
            .nth(1)
            .is_some()
    })
}

// For a handful of rays a direct scan costs less than building or searching the index.
const MIN_RAYS: usize = 16;

#[cfg(test)]
thread_local! {
    static PROBE_VISITS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

// Unassigned probes point to themselves. Follow links over assigned runs,
// shortening the chain for later searches starting at the same height.
fn next_probe(next: &mut [usize], mut i: usize) -> usize {
    while next[i] != i {
        next[i] = next[next[i]];
        i = next[i];
    }
    i
}

// Index the holes instead of the edges. Each shell can find all the
// horizontal rays in its bounding box, then visit just the rays each
// edge spans. Keep the original indices for emitting holes in input order.
fn indexed_parents(points: &Points, shells: &[Shell], holes: &[(Path, f64)]) -> Vec<Option<usize>> {
    let mut probes = Vec::with_capacity(holes.len());
    for (i, (ring, _)) in holes.iter().enumerate() {
        if let Some(p) = probe(points, ring) {
            probes.push((p, i));
        }
    }
    probes.sort_unstable_by(|(a, _), (b, _)| a[1].total_cmp(&b[1]));
    let mut parents = vec![None; holes.len()];
    let mut remaining = probes.len();
    // One extra link marks the end of the sorted probes.
    let mut next: Vec<_> = (0..=remaining).collect();
    let mut candidates = Vec::new();
    for (parent, shell) in shells.iter().enumerate() {
        let [xmin, ymin, xmax, ymax] = shell.bounds;
        let start = probes.partition_point(|(p, _)| p[1] < ymin);
        let end = probes.partition_point(|(p, _)| p[1] <= ymax);
        candidates.clear();
        let mut i = next_probe(&mut next, start);
        while i < end {
            #[cfg(test)]
            PROBE_VISITS.set(PROBE_VISITS.get() + 1);
            let (p, _) = probes[i];
            if xmin <= p[0] && p[0] <= xmax {
                candidates.push((p, i, false));
            }
            i = next_probe(&mut next, i + 1);
        }
        if candidates.len() < MIN_RAYS {
            for ([x, y], _, inside) in &mut candidates {
                *inside = shell.contains(points, *x, *y);
            }
        } else {
            // Consecutive edges share a vertex, so only one search per edge.
            let exterior = &shell.rings[0];
            let mut a = points[exterior[0]];
            let mut from = candidates.partition_point(|(p, _, _)| p[1] < a[1]);
            for &vertex in &exterior[1..] {
                let b = points[vertex];
                let to = candidates.partition_point(|(p, _, _)| p[1] < b[1]);
                for (p, _, inside) in &mut candidates[from.min(to)..from.max(to)] {
                    *inside ^= crosses(a, b, *p);
                }
                a = b;
                from = to;
            }
        }
        // Work backwards so consecutive removals share a single jump.
        for &(_, i, inside) in candidates.iter().rev() {
            if inside {
                parents[probes[i].1] = Some(parent);
                next[i] = next[i + 1];
                remaining -= 1;
            }
        }
        if remaining == 0 {
            break;
        }
    }
    parents
}

// A sliver at a peak can round to a clockwise triangle, even when each
// crossing is correctly rounded. Only consider this for an apparent hole
// with no shell. Keep genuine tiny shells and holes at their original size.
//
// In the signed double area, the coefficient of x[i] is y[i+1] - y[i-1],
// and similarly for y[i]. Estimate the effect of rounding each generated
// coordinate once. Original vertices have no interpolation uncertainty, but
// orientation arithmetic can still be unresolved on an almost flat cell.
fn unresolved_winding(points: &Points, ring: &[u32], area: f64) -> bool {
    let mut prev = points[ring[ring.len() - 2]];
    let mut uncertainty = 0.;
    for pair in ring.windows(2) {
        let i = pair[0];
        let p = points[i];
        let next = points[pair[1]];
        if i as usize >= points.topology().vertices.len() {
            let [dx, dy] = p.map(|v| v.abs() * (0.5 * f64::EPSILON));
            uncertainty += dx * (next[1] - prev[1]).abs() + dy * (next[0] - prev[0]).abs();
        }
        // The mesh and ring can use different origins for their orientation
        // tests. Account for cancellation at every local vertex as well as
        // rounding interpolated coordinates.
        let [x, y] = [prev[0] - p[0], prev[1] - p[1]];
        let [u, v] = [next[0] - p[0], next[1] - p[1]];
        uncertainty += (x.abs() * v.abs() + y.abs() * u.abs()) * (4. * f64::EPSILON);
        prev = p;
    }
    area.is_finite() && area.abs() <= uncertainty
}

// Turn the directed rings of a single band into MultiPolygon parts.
// The orientation convention lets us classify each ring independently.
pub(super) fn polygons(points: &Points, rings: Vec<Path>) -> Result<Vec<Shell>> {
    let mut shells = Vec::new();
    let mut holes = Vec::new();
    for ring in rings {
        // Translate the area calculation to the first vertex. Small rings
        // far from the origin lose precision in a global shoelace sum.
        // Only the sign and relative size matter, so keep twice the area.
        let origin = points[ring[0]];
        let [mut xmin, mut ymin] = origin;
        let [mut xmax, mut ymax] = origin;
        let mut area = 0.;
        for e in ring.windows(2) {
            let p = points[e[0]];
            area += cross(origin, p, points[e[1]]);
            xmin = xmin.min(p[0]);
            xmax = xmax.max(p[0]);
            ymin = ymin.min(p[1]);
            ymax = ymax.max(p[1]);
        }
        if !area.is_finite() {
            return Err(Error::DegenerateCell);
        }
        let width = xmax - xmin;
        let height = ymax - ymin;
        if area == 0. && width > 0. && height > 0. && width * height == 0. {
            // Distinguish an exactly flat contact from area lost to underflow.
            // Normalization is only a diagnostic. The original coordinates stay
            // untouched, and a result with unrepresentable area is rejected.
            let normalized = |id: u32| {
                let [x, y] = points[id];
                [(x - xmin) / width, (y - ymin) / height]
            };
            let origin = normalized(ring[0]);
            let area: f64 = ring
                .windows(2)
                .map(|e| cross(origin, normalized(e[0]), normalized(e[1])))
                .sum();
            if area != 0. {
                return Err(Error::DegenerateCell);
            }
        }
        // A positive ring encloses filled area and a negative ring encloses
        // a void. A zero-area contact contributes neither.
        if area > 0. {
            shells.push(Shell {
                area,
                rings: vec![ring],
                bounds: [xmin, ymin, xmax, ymax],
            });
        } else if area < 0. {
            holes.push((ring, area));
        }
    }
    if !holes.is_empty() {
        // A hole may lie inside several nested exteriors. The first match
        // in increasing area order is its immediate containing shell.
        shells.sort_unstable_by(|a, b| a.area.total_cmp(&b.area));
        let parents = (holes.len() >= MIN_RAYS).then(|| indexed_parents(points, &shells, &holes));
        for (i, (hole, area)) in holes.into_iter().enumerate() {
            let parent = match &parents {
                Some(parents) => parents[i],
                None => probe(points, &hole)
                    .and_then(|[x, y]| shells.iter().position(|s| s.contains(points, x, y))),
            }
            .or_else(|| retry_parent(points, &shells, &hole));
            if let Some(parent) = parent {
                shells[parent].rings.push(hole);
            } else if !unresolved_winding(points, &hole, area) {
                return Err(Error::OrphanHole);
            }
        }
    }
    Ok(shells)
}

#[cfg(test)]
mod tests;
