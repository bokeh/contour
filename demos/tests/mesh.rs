//! Check the domain and sampling density of uniform and graded meshes.
use contour::Point;
use contour_demo::graded::{radial_mesh, terrain_mesh, thermal_plate};
use contour_tools::{plate, surface, Plate};
use std::f64::consts::TAU;

fn covered_area(Plate { x, y, faces }: Plate) -> f64 {
    let mut area = 0.;
    for [a, b, c] in faces {
        let [a, b, c] = [a, b, c].map(|i| i as usize);
        let cross = (x[b] - x[a]) * (y[c] - y[a]) - (x[c] - x[a]) * (y[b] - y[a]);
        assert_ne!(cross, 0., "degenerate triangle {a}, {b}, {c}");
        area += cross.abs() / 2.;
    }
    area
}

#[test]
fn bore_removes_only_the_interior() {
    let bore = 48. * 32. * (TAU / 48.).sin();
    assert!((covered_area(plate(40)) - (7000. - bore)).abs() < 1e-8);
}

#[test]
fn thermal_refinement_follows_the_source_and_stays_at_the_bore() {
    for direction in [-1., 1.] {
        let source = [30. * direction, 15.];
        let mesh = thermal_plate(54, source);
        let nearby = |[cx, cy]: Point| {
            mesh.x
                .iter()
                .zip(&mesh.y)
                .filter(|&(&x, &y)| (x - cx).hypot(y - cy) < 3.)
                .count()
        };
        let far = nearby([-source[0], source[1]]);
        assert!(nearby(source) > 5 * far);
        assert!(nearby([0., 11.]) > 5 * far);
    }
}

#[test]
fn thermal_layers_preserve_the_domain_near_boundaries() {
    for density in [20, 54, 160] {
        for source in [[8.0001, 0.], [49., 34.3], [18., 10.]] {
            let mesh = thermal_plate(density, source);
            let mut rim = 0;
            for (&x, &y) in mesh.x.iter().zip(&mesh.y) {
                assert!(x.abs() <= 50. && y.abs() <= 35.);
                let radius = x.hypot(y);
                assert!(radius >= 8. - 1e-10);
                if (radius - 8.).abs() < 1e-10 {
                    rim += 1;
                }
            }
            assert!(rim >= 48);
            let bore = rim as f64 * 32. * (TAU / rim as f64).sin();
            assert!((covered_area(mesh) - (7000. - bore)).abs() < 1e-8);
        }
    }
}

#[test]
fn terrain_covers_the_rectangle() {
    for mesh in [
        surface(320, false),
        terrain_mesh(100, |x, _| x.abs()),
        radial_mesh(100, false, &[[0., 0.], [33., 20.]]),
    ] {
        assert!((covered_area(mesh) - 7000.).abs() < 1e-8);
    }
}
