//! Join directed segments into open strokes and closed rings using shared point IDs.

use super::{Edge, Error, Path, Points, Result, NONE};
use std::{
    collections::{BTreeMap, BTreeSet},
    f64::consts::TAU,
};

// Store one predecessor and successor per point ID in dense arrays.
// Only branches or coincident segments need a graph of neighbor sets.
// For a sorting approach see Jones et al. https://scholarsarchive.byu.edu/facpub/4298/
#[derive(Default)]
pub(super) struct Trace {
    next: Vec<u32>,
    prev: Vec<u32>,
}

impl Trace {
    pub(super) fn lines(&mut self, npoints: usize, edges: &[Edge]) -> Vec<Path> {
        if !self.link(npoints, edges) {
            return branched_lines(edges);
        }
        let mut paths = Vec::new();
        // Keep open strokes in endpoint encounter order for labels. If
        // the end comes first, trace back to the start before consuming
        // the chain. Cycles have no endpoint and are handled below.
        for &(a, b) in edges {
            if self.next[a as usize] != NONE
                && (self.prev[a as usize] == NONE || self.next[b as usize] == NONE)
            {
                let mut start = a;
                while self.prev[start as usize] != NONE {
                    start = self.prev[start as usize];
                }
                self.walk(start, &mut paths);
            }
        }
        self.walk_remaining(edges, &mut paths);
        paths
    }

    pub(super) fn rings(&mut self, points: &Points, edges: &[Edge]) -> Result<Vec<Path>> {
        if !self.link(points.len(), edges) {
            return branched_rings(points, edges);
        }
        let mut paths = Vec::new();
        self.walk_remaining(edges, &mut paths);
        if paths.iter().any(|p| p.first() != p.last()) {
            return Err(Error::OpenRing);
        }
        Ok(paths)
    }

    #[cfg(test)]
    pub(super) fn links_are_clear(&self) -> bool {
        self.next.iter().chain(&self.prev).all(|&v| v == NONE)
    }

    // False means a vertex needs a full adjacency list.
    fn link(&mut self, npoints: usize, edges: &[Edge]) -> bool {
        self.next.resize(npoints, NONE);
        self.prev.resize(npoints, NONE);
        for &(a, b) in edges {
            // A second outgoing or incoming edge makes a chain ambiguous.
            // A reverse edge needs cancellation for rings or deduplication
            // for strokes. Fall back for this level or band as a whole.
            if self.next[a as usize] != NONE
                || self.prev[b as usize] != NONE
                || self.next[b as usize] == a
            {
                // Discard the partial chains before handing off to the graph tracer.
                for &(u, v) in edges {
                    self.next[u as usize] = NONE;
                    self.prev[v as usize] = NONE;
                }
                return false;
            }
            self.next[a as usize] = b;
            self.prev[b as usize] = a;
        }
        true
    }

    fn walk(&mut self, start: u32, out: &mut Vec<Path>) {
        if self.next[start as usize] == NONE {
            return;
        }
        let mut path = vec![start];
        let mut p = start;
        loop {
            // Consume each outgoing edge once. In a loop the walk
            // will revisit the start and find that edge consumed.
            let q = std::mem::replace(&mut self.next[p as usize], NONE);
            if q == NONE {
                break;
            }
            path.push(q);
            p = q;
        }
        out.push(path);
    }

    fn walk_remaining(&mut self, edges: &[Edge], out: &mut Vec<Path>) {
        // Walking consumes every outgoing link. Release the incoming
        // links here, after all open starts have been identified.
        for &(a, b) in edges {
            self.walk(a, out);
            self.prev[b as usize] = NONE;
        }
    }
}

// Exact-level contacts require full adjacency. For lines, merge coincident
// strokes and split at branches. For bands, opposing plateau edges cancel.
fn branched_lines(edges: &[Edge]) -> Vec<Path> {
    // For a line, permit walking a segment in either direction. The
    // signed adjacency entries remember its preferred direction. A flat
    // edge emitted in both directions gets +1 on both sides and casts
    // no vote. Ordered maps make the remaining tie breaks reproducible.
    let mut graph = BTreeMap::<u32, BTreeMap<u32, i32>>::new();
    for &(a, b) in edges {
        graph.entry(a).or_default().insert(b, 1);
        graph.entry(b).or_default().entry(a).or_insert(-1);
    }
    // Stop at every vertex of degree other than two. Joining two
    // arbitrary arms of a branch would give a misleading continuous
    // stroke. Visit the remaining keys too, to cover closed loops.
    let ends: BTreeSet<_> = graph
        .iter()
        .filter(|(_, n)| n.len() != 2)
        .map(|(&a, _)| a)
        .collect();
    let starts: Vec<_> = ends.iter().chain(graph.keys()).copied().collect();
    let mut out = Vec::new();
    for start in starts {
        while !graph[&start].is_empty() {
            let mut path = vec![start];
            let mut direction = 0;
            let mut a = start;
            while let Some((b, sign)) = graph.get_mut(&a).unwrap().pop_first() {
                direction += sign - graph.get_mut(&b).unwrap().remove(&a).unwrap();
                path.push(b);
                a = b;
                if ends.contains(&a) {
                    break;
                }
            }
            if direction < 0 {
                path.reverse();
            }
            out.push(path);
        }
    }
    out
}

// A coincident pair of opposite edges bounds no filled area. Remove
// it before tracing, otherwise a plateau could generate a false hole.
fn branched_rings(points: &Points, edges: &[Edge]) -> Result<Vec<Path>> {
    let mut graph = BTreeMap::<u32, BTreeMap<u32, usize>>::new();
    for &(a, b) in edges {
        // Rounding can put several directed segments on the same edge.
        // Cancel one opposite occurrence at a time, retaining multiplicity.
        if let Some(count) = graph.get_mut(&b).and_then(|n| n.get_mut(&a)) {
            *count -= 1;
            if *count == 0 {
                graph.get_mut(&b).unwrap().remove(&a);
            }
        } else {
            *graph.entry(a).or_default().entry(b).or_default() += 1;
        }
    }
    let mut out = Vec::new();
    let starts: Vec<_> = graph.keys().copied().collect();
    for start in starts {
        if graph[&start].is_empty() {
            continue;
        }
        let mut path = vec![start];
        let mut seen = BTreeMap::from([(start, 0)]);
        loop {
            let a = *path.last().unwrap();
            let choices = graph.get_mut(&a).ok_or(Error::OpenRing)?;
            if choices.is_empty() {
                if path.len() != 1 {
                    return Err(Error::OpenRing);
                }
                break;
            }
            let b = if choices.len() == 1 || path.len() == 1 {
                *choices.keys().next().unwrap()
            } else {
                let [x, y] = points[a];
                let angle = |v: u32| {
                    let [u, w] = points[v];
                    (w - y).atan2(u - x)
                };
                // Several regions can meet at a single vertex. Look back
                // along the incoming edge and take the first outgoing ray
                // clockwise from it. The same region stays on the left.
                let back = angle(path[path.len() - 2]);
                let turn = |v| (back - angle(v)).rem_euclid(TAU);
                *choices
                    .keys()
                    .min_by(|&&i, &&j| turn(i).total_cmp(&turn(j)))
                    .unwrap()
            };
            let count = choices.get_mut(&b).unwrap();
            *count -= 1;
            if *count == 0 {
                choices.remove(&b);
            }
            // The walk can close a loop at an intermediate vertex before
            // it returns to its start. Emit the closed suffix and keep the
            // prefix, including the shared vertex, for the remaining edges.
            if let Some(&index) = seen.get(&b) {
                let mut ring = path[index..].to_vec();
                ring.push(b);
                out.push(ring);
                for p in path.drain(index + 1..) {
                    seen.remove(&p);
                }
            } else {
                seen.insert(b, path.len());
                path.push(b);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
