//! Run with cargo test. No third-party crates are required.
//! Unit tests run with native pointers. The Wasmtime tests in
//! tools/src/host/tests.rs exercise the compiled module's memory contract.

use super::*;
use std::ops::Range;

pub(super) const INF: f64 = f64::INFINITY;
pub(super) const NEG: f64 = f64::NEG_INFINITY;
pub(super) const NAN: f64 = f64::NAN;

mod engine;
mod limits;
mod properties;
mod topology;

// Report completed inputs once per sweep. The coverage job also sums these lines.
pub(super) fn report_cases(label: &str, cases: usize) {
    assert!(cases > 0);
    println!("{cases} generated cases for {label}");
}

pub(super) fn vertices<const N: usize>(points: [Point; N]) -> Points {
    let mut result = Points::default();
    result.local.vertices = points.into();
    result
}

pub(super) fn grid(nx: usize, z: &[f64], levels: &[f64]) -> Input {
    assert_eq!(z.len() % nx, 0);
    let axis = |n: usize| (0..n).map(|i| i as f64).collect();
    Input {
        nx,
        x: axis(nx),
        y: axis(z.len() / nx),
        z: z.to_vec(),
        levels: levels.to_vec(),
        ..Input::default()
    }
}

pub(super) fn triangles(points: &[Point], faces: &[[u32; 3]], z: &[f64], levels: &[f64]) -> Input {
    assert_eq!(points.len(), z.len());
    Input {
        x: points.iter().map(|p| p[0]).collect(),
        y: points.iter().map(|p| p[1]).collect(),
        faces: faces.to_vec(),
        mask: vec![0; faces.len()],
        z: z.to_vec(),
        levels: levels.to_vec(),
        ..Input::default()
    }
}

pub(super) fn square(z: &[f64; 4], levels: &[f64]) -> Input {
    triangles(
        &[[0., 0.], [1., 0.], [0., 1.], [1., 1.]],
        &[[0, 1, 3], [0, 3, 2]],
        z,
        levels,
    )
}

pub(super) fn solve(input: Input) -> Engine {
    let mut engine = Engine {
        input,
        ..Engine::default()
    };
    compute(&mut engine, Layers::Both);
    engine
}

pub(super) fn compute(engine: &mut Engine, layers: Layers) {
    engine
        .compute(layers)
        .unwrap_or_else(|code| panic!("error {code} for z = {:?}", engine.input.z));
    validate(&engine.output, engine.input.levels.len(), layers);
}

pub(super) fn near(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 1e-10 * expected.abs().max(1.),
        "expected {expected}, got {actual}"
    );
}

// Integrate x dy around a closed polygon. Use the first x as the origin to
// avoid cancellation at large coordinate offsets. This is independent of the
// kernel's fan of oriented triangles.
fn signed_area(points: &[Point]) -> f64 {
    let x0 = points[0][0];
    points
        .windows(2)
        .map(|p| ((p[0][0] - x0) + (p[1][0] - x0)) * (p[1][1] - p[0][1]) / 2.)
        .sum()
}

fn span(offsets: &[u32], i: usize) -> Range<usize> {
    offsets[i] as usize..offsets[i + 1] as usize
}

pub(super) fn paths(o: &Output, level: usize) -> Vec<&[Point]> {
    span(&o.levels, level)
        .map(|i| &o.lines[span(&o.paths, i)])
        .collect()
}

pub(super) fn ring(o: &Output, index: usize) -> &[Point] {
    &o.fills[span(&o.rings, index)]
}

fn areas(o: &Output) -> Vec<f64> {
    (0..o.bands.len() - 1)
        .map(|band| {
            span(&o.bands, band)
                .flat_map(|p| span(&o.polygons, p))
                .map(|r| signed_area(ring(o, r)))
                .sum()
        })
        .collect()
}

pub(super) fn check_areas(o: &Output, expected: &[f64]) {
    let got = areas(o);
    assert_eq!(got.len(), expected.len());
    for (&a, &b) in got.iter().zip(expected) {
        near(a, b)
    }
}

fn check_offsets(offsets: &[u32], len: usize, allow_empty: bool) {
    assert_eq!(offsets.first(), Some(&0));
    assert_eq!(*offsets.last().unwrap() as usize, len);
    assert!(offsets.windows(2).all(|pair| if allow_empty {
        pair[0] <= pair[1]
    } else {
        pair[0] < pair[1]
    }));
}

// Check all levels of nesting, even when a test is only interested in one
// coordinate. A valid shape alone does not imply a valid MultiPolygon.
fn validate(o: &Output, levels: usize, layers: Layers) {
    validate_structure(o, levels, layers);
    for p in 0..o.polygons.len() - 1 {
        let mut total = 0.;
        for (i, r) in span(&o.polygons, p).enumerate() {
            let points = ring(o, r);
            let area = signed_area(points);
            assert!(
                if i == 0 { area > 0. } else { area < 0. },
                "bad winding for ring {i}: {points:?}"
            );
            total += area;
        }
        assert!(total > 0., "holes consume exterior of polygon {p}");
    }
}

// At extreme aspect ratios the independent area oracle can itself cancel
// to zero. These structural checks still apply to every extraction.
pub(super) fn validate_structure(o: &Output, levels: usize, layers: Layers) {
    let nlines = if layers != Layers::Fills { levels } else { 0 };
    let nbands = if layers != Layers::Lines {
        levels.saturating_sub(1)
    } else {
        0
    };
    assert_eq!(o.levels.len(), nlines + 1);
    assert_eq!(o.bands.len(), nbands + 1);
    check_offsets(&o.paths, o.lines.len(), false);
    check_offsets(&o.levels, o.paths.len() - 1, true);
    check_offsets(&o.rings, o.fills.len(), false);
    check_offsets(&o.polygons, o.rings.len() - 1, false);
    check_offsets(&o.bands, o.polygons.len() - 1, true);
    assert!(o
        .lines
        .iter()
        .chain(&o.fills)
        .flatten()
        .all(|v| v.is_finite()));
    for k in 0..o.paths.len() - 1 {
        assert!(span(&o.paths, k).len() >= 2)
    }
    for r in 0..o.rings.len() - 1 {
        let points = ring(o, r);
        assert!(points.len() >= 4);
        assert_eq!(points.first(), points.last());
    }
}

fn same_output(a: &Output, b: &Output) {
    assert_eq!(a.lines, b.lines);
    assert_eq!(a.paths, b.paths);
    assert_eq!(a.levels, b.levels);
    assert_eq!(a.fills, b.fills);
    assert_eq!(a.rings, b.rings);
    assert_eq!(a.polygons, b.polygons);
    assert_eq!(a.bands, b.bands);
}
