//! Voltage on a uniform resistive sheet with three contacts and a grounded frame.
use super::fem::{frame, Responses, Sheet};
use contour::Point;
use plotters::style::RGBColor;

pub const PADS: [Point; 3] = [[-13., 19.], [13., 0.], [-13., -19.]];
// A neutral band keeps grounded frame triangles from appearing negative.
pub const LEVELS: &[f64] = &[
    -11., -8., -6., -4., -2., -1., -0.1, 0.1, 1., 2., 4., 6., 8., 11.,
];
pub const COLORS: &[RGBColor] = &[
    RGBColor(43, 32, 94),
    RGBColor(61, 60, 141),
    RGBColor(60, 101, 176),
    RGBColor(77, 148, 191),
    RGBColor(137, 194, 207),
    RGBColor(205, 230, 224),
    RGBColor(249, 246, 224),
    RGBColor(253, 238, 198),
    RGBColor(254, 204, 131),
    RGBColor(249, 157, 84),
    RGBColor(227, 96, 63),
    RGBColor(179, 49, 60),
    RGBColor(117, 24, 56),
];

pub const HALF_LENGTH: f64 = 22.;
pub const RADIUS: f64 = 3.5;

fn distance([x, y]: Point, [a, b]: Point) -> f64 {
    ((x - a).abs() - HALF_LENGTH).max(0.).hypot(y - b) - RADIUS
}

pub fn boundary_distance(x: f64, y: f64) -> f64 {
    PADS.into_iter()
        .map(|pad| distance([x, y], pad).abs())
        .fold(f64::INFINITY, f64::min)
}

pub fn mesh(density: usize) -> contour_tools::Plate {
    // Resolve the jump from prescribed voltage to free nodes on both sides of the contact rim.
    let h = 88. / density as f64;
    contour_demo::graded::graded_mesh(
        [(0.58 * h, -1.5), (h, -4.), (1.68 * h, f64::NEG_INFINITY)],
        |x, y| -boundary_distance(x, y),
    )
}

pub fn responses(points: &[Point], faces: &[[u32; 3]]) -> Responses {
    let sheet = Sheet::new(points, faces);
    // Each electrode is a horizontal strip with round ends.
    let contacts: Vec<_> = points
        .iter()
        .map(|&point| PADS.iter().position(|&pad| distance(point, pad) <= 0.))
        .collect();
    let fixed: Vec<_> = points
        .iter()
        .zip(&contacts)
        .map(|(&p, pad)| frame(p) || pad.is_some())
        .collect();
    std::array::from_fn(|i| {
        let voltage = contacts
            .iter()
            .map(|&pad| f64::from(pad == Some(i)))
            .collect();
        sheet.solve(&fixed, voltage, vec![0.; points.len()])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contacts_keep_their_prescribed_voltage_at_both_density_limits() {
        for density in [20, 110] {
            for mesh in [mesh(density), contour_tools::surface(density, false)] {
                let points: Vec<_> = mesh.x.iter().zip(&mesh.y).map(|(&x, &y)| [x, y]).collect();
                for (active, response) in responses(&points, &mesh.faces).iter().enumerate() {
                    let mut contact_nodes = [0; 3];
                    for (&point, &voltage) in points.iter().zip(response) {
                        assert!((-1e-7..=1. + 1e-7).contains(&voltage));
                        if frame(point) {
                            assert_eq!(voltage, 0.);
                        }
                        if let Some(contact) =
                            PADS.iter().position(|&pad| distance(point, pad) <= 0.)
                        {
                            contact_nodes[contact] += 1;
                            assert_eq!(voltage, f64::from(contact == active));
                        }
                    }
                    assert!(contact_nodes.iter().all(|&count| count > 0));
                }
            }
        }
    }
}
