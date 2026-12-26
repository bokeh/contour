//! Potential flow around a circular cylinder on a polar grid.
use contour::Point;
use plotters::style::RGBColor;
use std::f64::consts::TAU;

pub const RADIUS: f64 = 10.;
// The outer ring encloses all four corners of the 100 × 70 viewport.
const OUTER: f64 = 64.;

pub const LEVELS: &[f64] = &[
    -9., -4., -3.5, -3., -2.5, -2., -1.5, -1., -0.5, 0., 0.5, 1., 1.5, 2., 2.5, 3., 3.5, 4., 9.,
];
pub const COLORS: &[RGBColor] = &[
    RGBColor(27, 53, 98),
    RGBColor(31, 78, 127),
    RGBColor(34, 105, 150),
    RGBColor(37, 131, 164),
    RGBColor(38, 157, 175),
    RGBColor(61, 180, 178),
    RGBColor(110, 201, 181),
    RGBColor(166, 221, 189),
    RGBColor(218, 238, 207),
    RGBColor(255, 241, 196),
    RGBColor(255, 222, 161),
    RGBColor(253, 194, 128),
    RGBColor(250, 163, 103),
    RGBColor(237, 128, 87),
    RGBColor(217, 94, 79),
    RGBColor(185, 65, 76),
    RGBColor(147, 44, 76),
    RGBColor(104, 35, 73),
];

pub fn grid(nx: usize, ny: usize) -> Vec<Point> {
    // Rows are rings, columns are rays. Repeat the first ray exactly so the
    // two open edges of the grid coincide without a floating-point gap.
    let directions: Vec<_> = (0..nx)
        .map(|i| {
            let angle = -TAU * (i % (nx - 1)) as f64 / (nx - 1) as f64;
            let (sin, cos) = angle.sin_cos();
            [cos, sin]
        })
        .collect();
    let mut points = Vec::with_capacity(nx * ny);
    for j in 0..ny {
        let r = RADIUS * (OUTER / RADIUS).powf(j as f64 / (ny - 1) as f64);
        points.extend(directions.iter().map(|&[x, y]| [r * x, r * y]));
    }
    points
}

// Stream function in units of free-stream speed times cylinder radius.
// Positive circulation adds counterclockwise flow. Set the constant so
// the wall is the zero streamline, even after rounding the polar coordinates.
pub fn stream([x, y]: Point, (sin, cos): (f64, f64), circulation: f64) -> f64 {
    let r2 = (x * x + y * y) / (RADIUS * RADIUS);
    if r2 <= 1. + 4. * f64::EPSILON {
        return 0.;
    }
    (y * cos - x * sin) / RADIUS * (1. - 1. / r2) - 0.5 * circulation * r2.ln()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polar_rows_close_exactly_and_resolve_the_wall() {
        let nx = 97;
        let grid = grid(nx, 25);
        let rows: Vec<_> = grid.chunks_exact(nx).collect();
        for row in &rows {
            assert_eq!(row.first(), row.last());
        }
        for &point in rows[0] {
            assert_eq!(stream(point, 0.3_f64.sin_cos(), 1.), 0.);
        }
        assert!(rows[1][0][0] - RADIUS < OUTER - rows[23][0][0]);
        assert_eq!(rows[24][0][0], OUTER);
    }

    #[test]
    fn flow_rotates_and_circulation_shifts_both_sides_equally() {
        let horizontal = (0., 1.);
        let vertical = (1., 0.);
        let top = [0., 2. * RADIUS];
        let bottom = [0., -2. * RADIUS];
        assert_eq!(stream(top, horizontal, 0.), 1.5);
        assert_eq!(stream(bottom, horizontal, 0.), -1.5);
        assert_eq!(stream([-2. * RADIUS, 0.], vertical, 0.), 1.5);
        for p in [top, bottom] {
            let shift = stream(p, horizontal, 0.) - stream(p, horizontal, 1.);
            assert!((shift - 2_f64.ln()).abs() < 1e-14);
        }
    }
}
