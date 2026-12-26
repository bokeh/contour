//! Linear triangular elements for two small boundary-value problems.
//! Only the demos solve a PDE. The contour engine receives the resulting nodal samples.
use contour::Point;

type Edge = (usize, usize, f64);

pub struct Sheet {
    edges: Vec<Edge>,
    pub area: Vec<f64>,
}

impl Sheet {
    pub fn new(points: &[Point], faces: &[[u32; 3]]) -> Self {
        let mut edges = Vec::with_capacity(3 * faces.len());
        let mut area = vec![0.; points.len()];
        for face in faces {
            let [a, b, c] = face.map(|i| i as usize);
            for (i, j, k) in [(a, b, c), (b, c, a), (c, a, b)] {
                let [x, y] = points[k];
                let u = [points[i][0] - x, points[i][1] - y];
                let v = [points[j][0] - x, points[j][1] - y];
                let twice_area = (u[0] * v[1] - u[1] * v[0]).abs();
                // The stiffness contribution across ij is half the cotangent
                // of the opposite angle. Each basis function integrates to A/3.
                let weight = (u[0] * v[0] + u[1] * v[1]) / (2. * twice_area);
                edges.push((i, j, weight));
                area[k] += twice_area / 6.;
            }
        }
        Self { edges, area }
    }

    // Solve K u = load with prescribed values held fixed. All meshes here
    // have a fixed outer frame, so the free block is positive definite.
    pub fn solve(&self, fixed: &[bool], mut u: Vec<f64>, mut load: Vec<f64>) -> Vec<f64> {
        let apply = |x: &[f64], y: &mut [f64]| {
            y.fill(0.);
            for &(i, j, w) in &self.edges {
                let flux = w * (x[i] - x[j]);
                y[i] += flux;
                y[j] -= flux;
            }
            for (yi, &pin) in y.iter_mut().zip(fixed) {
                if pin {
                    *yi = 0.;
                }
            }
        };
        let dot = |x: &[f64], y: &[f64]| x.iter().zip(y).map(|(a, b)| a * b).sum::<f64>();
        let mut product = vec![0.; u.len()];
        apply(&u, &mut product);
        for ((r, &ku), &pin) in load.iter_mut().zip(&product).zip(fixed) {
            *r = if pin { 0. } else { *r - ku };
        }
        // Conjugate gradients on the free nodes. A zero residual also
        // handles a load entirely contained in a clamped region.
        let mut residual = load;
        let mut direction = residual.clone();
        let mut norm2 = dot(&residual, &residual);
        let tolerance = norm2 * 1e-16;
        for _ in 0..u.len() {
            if norm2 <= tolerance {
                return u;
            }
            apply(&direction, &mut product);
            let step = norm2 / dot(&direction, &product);
            for i in 0..u.len() {
                u[i] += step * direction[i];
                residual[i] -= step * product[i];
            }
            let next = dot(&residual, &residual);
            for (d, r) in direction.iter_mut().zip(&residual) {
                *d = r + (next / norm2) * *d;
            }
            norm2 = next;
        }
        assert!(norm2 <= tolerance, "demo FEM solver did not converge");
        u
    }
}

pub fn frame([x, y]: Point) -> bool {
    x.abs() == 50. || y.abs() == 35.
}

// Linearity lets the sliders combine three unit solutions without
// assembling or solving another system while the mesh is unchanged.
pub type Responses = [Vec<f64>; 3];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn linear_potential_is_exact_on_irregular_triangles() {
        let points = [[0., 0.], [2., 0.], [2., 1.], [0., 1.], [0.7, 0.4]];
        let sheet = Sheet::new(&points, &[[0, 1, 4], [1, 2, 4], [2, 3, 4], [3, 0, 4]]);
        assert!((sheet.area.iter().sum::<f64>() - 2.).abs() < 1e-12);
        let u = sheet.solve(
            &[true, true, true, true, false],
            vec![0., 2., 2., 0., 0.],
            vec![0.; 5],
        );
        assert!((u[4] - 0.7).abs() < 1e-12);
    }

    #[test]
    fn linear_potential_is_exact_across_obtuse_elements() {
        let points = [[-4., 0.], [0., -1.], [4., 0.], [0., 1.], [3., 0.]];
        let sheet = Sheet::new(&points, &[[0, 1, 4], [1, 2, 4], [2, 3, 4], [3, 0, 4]]);
        let u = sheet.solve(
            &[true, true, true, true, false],
            vec![-4., 0., 4., 0., 0.],
            vec![0.; 5],
        );
        assert!((u[4] - 3.).abs() < 1e-12, "{} != 3", u[4]);
    }

    #[test]
    fn uniform_load_on_four_equal_elements() {
        let points = [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.], [0., 0.]];
        let sheet = Sheet::new(&points, &[[0, 1, 4], [1, 2, 4], [2, 3, 4], [3, 0, 4]]);
        // The center has diagonal stiffness 4 and integrated unit load 4/3.
        let u = sheet.solve(
            &[true, true, true, true, false],
            vec![0.; 5],
            sheet.area.clone(),
        );
        assert!((u[4] - 1. / 3.).abs() < 1e-12);
        assert_eq!(u[..4], [0.; 4]);
    }

    #[test]
    fn quadratic_potential_has_the_expected_distributed_load() {
        let n = 9;
        let points: Vec<_> = (0..n * n)
            .map(|i| [(i % n) as f64 / 8., (i / n) as f64 / 8.])
            .collect();
        let mut faces = Vec::new();
        for y in 0..n - 1 {
            for x in 0..n - 1 {
                let a = (y * n + x) as u32;
                faces.extend([
                    [a, a + 1, a + n as u32],
                    [a + 1, a + n as u32 + 1, a + n as u32],
                ]);
            }
        }
        let fixed: Vec<_> = points
            .iter()
            .map(|&[x, y]| x == 0. || x == 1. || y == 0. || y == 1.)
            .collect();
        let exact: Vec<_> = points.iter().map(|&[x, y]| x * x + y * y).collect();
        let initial = exact
            .iter()
            .zip(&fixed)
            .map(|(&u, &pin)| if pin { u } else { 0. })
            .collect();
        let sheet = Sheet::new(&points, &faces);
        // -Laplacian(x² + y²) = -4. Nodal quadrature is exact for this load.
        let load = sheet.area.iter().map(|area| -4. * area).collect();
        let result = sheet.solve(&fixed, initial, load);
        for (&actual, &expected) in result.iter().zip(&exact) {
            assert!((actual - expected).abs() < 1e-8, "{actual} != {expected}");
        }
    }
}
