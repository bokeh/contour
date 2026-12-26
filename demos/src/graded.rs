//! Spatially graded inputs for the triangle demos.
use contour::Point;
use contour_tools::{bore_points, jittered_grid, triangulate, Plate};
use std::f64::consts::TAU;

/// Refine the bore and the moving heat source together.
pub fn thermal_plate(density: usize, source: Point) -> Plate {
    radial_mesh(density, true, &[source])
}

/// Refine concentric layers around a bore, localized sources, or both.
pub fn radial_mesh(density: usize, bore: bool, sources: &[Point]) -> Plate {
    // Keep the total vertex budget close to a uniform mesh at this density.
    // A bore needs more points than a single point source at the same spacing.
    let (fine, growth, outer) = match (bore, sources.is_empty()) {
        (true, true) => (0.35_f64, 0.071, 1.71),
        (true, false) => (0.38, 0.077, 1.85),
        (false, _) => (0.23, 0.085, 1.85),
    };
    let step = 100. / density as f64;
    let coarse = outer * step;
    let spacing = |distance: f64| (step * fine.hypot(growth * distance)).min(coarse);
    let rim = if bore {
        48.max((TAU * 8. / spacing(0.)).round() as usize)
    } else {
        0
    };
    let mut points = bore_points(rim);
    perimeter(&mut points, |x, y| {
        sources
            .iter()
            .map(|&[cx, cy]| spacing((x - cx).hypot(y - cy)))
            .fold(coarse, f64::min)
    });
    {
        let mut add = interior(&mut points, coarse, bore);
        for &[x, y] in sources {
            add(x, y, spacing(0.));
        }
        // Advance all fronts together so the finer layer wins at intersections.
        let mut distance = 0.;
        let mut h = spacing(distance);
        while h < coarse {
            // The altitude of an equilateral triangle is about 0.87 edge lengths.
            distance += 0.87 * h;
            h = spacing(distance);
            let mut ring = |x: f64, y: f64, r: f64| {
                let n = (TAU * r / h).round() as usize;
                for i in 0..n {
                    let angle = TAU * (i as f64 + 0.5) / n as f64;
                    let (s, c) = angle.sin_cos();
                    add(x + r * c, y + r * s, h);
                }
            };
            if bore {
                ring(0., 0., 8. + distance);
            }
            for &[x, y] in sources {
                ring(x, y, distance);
            }
        }
        jittered_grid((100. / coarse).round() as usize, 0.3, |x, y| {
            add(x, y, coarse)
        });
    }
    triangulate(points, rim)
}

/// Place the finest samples on steep or broken ground, then fill the gaps
/// with successively coarser grids. Relief is in metres per DEM pixel.
pub fn terrain_mesh(density: usize, relief: impl Fn(f64, f64) -> f64) -> Plate {
    let step = 100. / (1.04 * density as f64 + 3.);
    let layers = [(0.58 * step, 15.), (0.95 * step, 6.), (1.65 * step, 0.)];
    graded_mesh(layers, relief)
}

/// Sample three spacing layers from the highest priority region outwards.
pub fn graded_mesh(layers: [(f64, f64); 3], priority: impl Fn(f64, f64) -> f64) -> Plate {
    let coarse = layers[2].0;
    let mut points = Vec::new();
    perimeter(&mut points, |x, y| {
        let value = priority(x, y);
        layers
            .iter()
            .find(|&&(_, limit)| value >= limit)
            .map_or(coarse, |l| l.0)
    });
    {
        let mut add = interior(&mut points, coarse, false);
        for (h, limit) in layers {
            jittered_grid((100. / h).round() as usize, 0.35, |x, y| {
                if h == coarse || priority(x, y) >= limit {
                    add(x, y, h);
                }
            });
        }
    }
    triangulate(points, 0)
}

fn perimeter(points: &mut Vec<Point>, spacing: impl Fn(f64, f64) -> f64) {
    // Retain all four corners without leaving a tiny last segment.
    for (start, direction, length) in [
        ([-50., -35.], [1., 0.], 100.),
        ([50., -35.], [0., 1.], 70.),
        ([50., 35.], [-1., 0.], 100.),
        ([-50., 35.], [0., -1.], 70.),
    ] {
        let mut d = 0.;
        loop {
            let x = start[0] + d * direction[0];
            let y = start[1] + d * direction[1];
            points.push([x, y]);
            let h = spacing(x, y);
            if length - d < 1.5 * h {
                break;
            }
            d += h;
        }
    }
}

fn interior(points: &mut Vec<Point>, coarse: f64, bore: bool) -> impl FnMut(f64, f64, f64) + '_ {
    // A small spatial index keeps nodes apart where the sampling layers
    // overlap. The largest exclusion radius fits in one bucket.
    const SEPARATION: f64 = 0.68;
    let cell = SEPARATION * coarse;
    let cols = (100. / cell).ceil() as usize + 3;
    let rows = (70. / cell).ceil() as usize + 3;
    let bucket = move |[x, y]: Point| {
        (1 + ((y + 35.) / cell) as usize) * cols + 1 + ((x + 50.) / cell) as usize
    };
    let mut bins = vec![Vec::new(); cols * rows];
    for (i, &p) in points.iter().enumerate() {
        bins[bucket(p)].push(i);
    }
    move |x: f64, y: f64, h: f64| {
        if x.abs() > 50. - 0.5 * h || y.abs() > 35. - 0.5 * h || (bore && x.hypot(y) < 8. + 0.5 * h)
        {
            return;
        }
        let index = bucket([x, y]);
        for row in [index - cols, index, index + cols] {
            for &i in bins[row - 1..=row + 1].iter().flatten() {
                let [a, b] = points[i];
                if (a - x).powi(2) + (b - y).powi(2) < (SEPARATION * h).powi(2) {
                    return;
                }
            }
        }
        bins[index].push(points.len());
        points.push([x, y]);
    }
}
