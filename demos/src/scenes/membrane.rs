//! Small deflections of a tensioned membrane fixed to a frame and central collar.
use super::fem::{frame, Responses, Sheet};
use contour::Point;
use plotters::style::RGBColor;

pub const PADS: [Point; 3] = [[-22., 9.], [2., -19.], [24., 12.]];
pub const LEVELS: &[f64] = &[
    -2., -0.5, -0.35, -0.23, -0.15, -0.09, -0.05, -0.02, 0.02, 0.05, 0.09, 0.15, 0.23, 0.35, 0.5,
    2.,
];
pub const COLORS: &[RGBColor] = &[
    RGBColor(14, 49, 72),
    RGBColor(13, 82, 101),
    RGBColor(24, 119, 130),
    RGBColor(63, 159, 159),
    RGBColor(123, 199, 184),
    RGBColor(193, 229, 208),
    RGBColor(221, 241, 225),
    RGBColor(249, 246, 224),
    RGBColor(253, 232, 180),
    RGBColor(250, 219, 155),
    RGBColor(243, 194, 118),
    RGBColor(228, 169, 102),
    RGBColor(201, 118, 77),
    RGBColor(161, 72, 61),
    RGBColor(99, 43, 54),
];

pub fn responses(points: &[Point], faces: &[[u32; 3]]) -> Responses {
    let sheet = Sheet::new(points, faces);
    let fixed: Vec<_> = points
        .iter()
        .map(|&p| frame(p) || p[0].hypot(p[1]) <= 8. + 1e-10)
        .collect();
    PADS.map(|[cx, cy]| {
        // Integrate a smooth pressure patch with nodal quadrature. Coordinates
        // and displacement are in mm, pressure in Pa and tension in N/m.
        let tension = 14.;
        let load = points
            .iter()
            .zip(&sheet.area)
            .map(|(&[x, y], area)| {
                let r2 = ((x - cx).powi(2) + (y - cy).powi(2)) / 100.;
                area * (1. - r2).max(0.).powi(2) / (1000. * tension)
            })
            .collect();
        sheet.solve(&fixed, vec![0.; points.len()], load)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_pressure_matches_a_single_free_node_patch_in_si_units() {
        let [x, y] = PADS[0];
        let points = [[-50., -35.], [50., -35.], [50., 35.], [-50., 35.], [x, y]];
        let response = responses(&points, &[[0, 1, 4], [1, 2, 4], [2, 3, 4], [3, 0, 4]]);
        // On each triangle the free basis gradient is 1 / altitude. Its
        // integrated stiffness is base / (2 * altitude).
        let diagonal = 50. / (35. - y) + 50. / (35. + y) + 35. / (50. - x) + 35. / (50. + x);
        // The only free node is at the unit-pressure peak. Its quadrature
        // area is one third of the sheet. Calculate force in N and solve
        // with tension in N/m before converting displacement to mm.
        let force = 0.100 * 0.070 / 3.;
        let expected_mm = 1000. * force / (14. * diagonal);
        assert!((response[0][4] - expected_mm).abs() < 1e-12);
        assert_eq!(response[0][..4], [0.; 4]);
        assert_eq!(response[1], [0.; 5]);
        assert_eq!(response[2], [0.; 5]);
    }
}
