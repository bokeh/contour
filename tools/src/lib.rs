//! Shared mesh inputs for Contour Lab, the SVG examples and the benchmarks.

use contour::Point;
use std::f64::consts::TAU;

pub const SIZES: [(usize, usize); 4] = [(125, 88), (275, 193), (610, 427), (860, 602)];
pub const LEVELS: [f64; 9] = [20., 30., 40., 50., 60., 70., 80., 90., 100.];

pub fn axis(half_width: f64, n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| half_width * (2. * i as f64 / (n - 1) as f64 - 1.))
        .collect()
}

pub struct Plate {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub faces: Vec<[u32; 3]>,
}

/// A jittered plate with a circular bore. Keep the rim and outer boundary fixed.
pub fn plate(nx: usize) -> Plate {
    surface(nx, true)
}

/// Use the same jittered triangulation for the plate and full terrain patches.
pub fn surface(nx: usize, bore: bool) -> Plate {
    let step = 100. / nx as f64;
    let rim = if bore {
        48.max((TAU * 8. / step).round() as usize)
    } else {
        0
    };
    let mut points = bore_points(rim);
    jittered_grid(nx, 0.6, |x, y| {
        if !bore || x.hypot(y) > 8. + 0.7 * step {
            points.push([x, y]);
        }
    });
    triangulate(points, rim)
}

/// Sample the rectangle reproducibly, leaving the outer boundary fixed.
pub fn jittered_grid(nx: usize, jitter: f64, mut visit: impl FnMut(f64, f64)) {
    let mut rng = fastrand::Rng::with_seed(42);
    let ny = (0.7 * nx as f64).round_ties_even() as usize;
    let step = 100. / nx as f64;
    let xs = axis(50., nx + 1);
    for row in axis(35., ny + 1) {
        for &col in &xs {
            let (mut x, mut y) = (col, row);
            if x.abs() < 50. && y.abs() < 35. {
                x += (rng.f64() - 0.5) * jitter * step;
                y += (rng.f64() - 0.5) * jitter * step;
            }
            visit(x, y);
        }
    }
}

/// Start the point list with the bore rim so triangulation can remove its interior.
pub fn bore_points(rim: usize) -> Vec<Point> {
    (0..rim)
        .map(|i| {
            let a = TAU * i as f64 / rim as f64;
            [8. * a.cos(), 8. * a.sin()]
        })
        .collect()
}

/// Connect the samples, excluding the bore defined by the first `rim` points.
pub fn triangulate(points: Vec<Point>, rim: usize) -> Plate {
    let faces = triangular::triangulate(&points)
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|t| t.iter().any(|&i| i as usize >= rim))
        .copied()
        .collect();
    let (x, y) = points.into_iter().map(|[x, y]| (x, y)).unzip();
    Plate { x, y, faces }
}

#[cfg(feature = "wasmtime")]
pub mod host;
