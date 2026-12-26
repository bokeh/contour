//! Independent area calculations and deterministic generated inputs.
//! These checks do not call any contour implementation for expected values.
use super::*;

// Fraction of a triangle at or below h. Sort its heights, then use the
// similar triangles at the low and high ends. The order of the branches
// also handles a flat side or a constant face without dividing by zero.
fn triangle_cdf(mut values: [f64; 3], h: f64) -> f64 {
    values.sort_by(f64::total_cmp);
    let [a, b, c] = values;
    if h >= c {
        1.
    } else if h <= a {
        0.
    } else if h < b {
        (h - a).powi(2) / ((b - a) * (c - a))
    } else {
        1. - (c - h).powi(2) / ((c - a) * (c - b))
    }
}

fn triangle_bands(input: &Input) -> Vec<f64> {
    let mut areas = vec![0.; input.levels.len() - 1];
    for (face, &mask) in input.faces.iter().zip(&input.mask) {
        let z = face.map(|i| input.z[i as usize]);
        if mask != 0 || z.iter().any(|x| !x.is_finite()) {
            continue;
        }
        let [a, b, c] = face.map(|i| [input.x[i as usize], input.y[i as usize]]);
        let area = signed_area(&[a, b, c, a]).abs();
        for (sum, pair) in areas.iter_mut().zip(input.levels.windows(2)) {
            *sum += area * (triangle_cdf(z, pair[1]) - triangle_cdf(z, pair[0]));
        }
    }
    areas
}

// For a unit square, a single high corner contributes a triangle. Two
// adjacent high corners form a trapezoid. Opposite high corners form two
// triangles or the complement of the two low corner triangles. Compute the
// areas from edge lengths alone, without constructing or joining any paths.
fn square_above(z: [f64; 4], h: f64) -> f64 {
    let high = z.map(|v| v > h);
    let fraction = |a: usize, b: usize| (h - z[a]) / (z[b] - z[a]);
    let corner = |i: usize| fraction(i, (i + 3) % 4) * fraction(i, (i + 1) % 4) / 2.;
    let sum = |side: bool| (0..4).filter(|&i| high[i] == side).map(corner).sum::<f64>();
    match high.into_iter().filter(|&v| v).count() {
        0 => 0.,
        4 => 1.,
        1 => sum(true),
        3 => 1. - sum(false),
        _ if high[0] == high[2] => {
            if z.iter().sum::<f64>() > 4. * h {
                1. - sum(false)
            } else {
                sum(true)
            }
        }
        _ => {
            let i = (0..4).find(|&j| high[j] && high[(j + 1) % 4]).unwrap();
            (fraction(i, (i + 3) % 4) + fraction((i + 1) % 4, (i + 2) % 4)) / 2.
        }
    }
}

fn grid_bands(input: &Input) -> Vec<f64> {
    let n = input.nx;
    let mut above = vec![0.; input.levels.len()];
    for j in 0..input.z.len() / n - 1 {
        for i in 0..n - 1 {
            let k = j * n + i;
            let corners = [k, k + 1, k + n + 1, k + n].map(|v| input.z[v]);
            let valid: Vec<_> = corners.into_iter().filter(|v| v.is_finite()).collect();
            for (sum, &h) in above.iter_mut().zip(&input.levels) {
                *sum += match valid.as_slice() {
                    [a, b, c] => 0.5 * (1. - triangle_cdf([*a, *b, *c], h)),
                    [_, _, _, _] => square_above(corners, h),
                    _ => 0.,
                };
            }
        }
    }
    above.windows(2).map(|pair| pair[0] - pair[1]).collect()
}

fn compare_case(input: Input, expected: &[f64], id: usize) {
    let e = solve(input);
    let got = areas(&e.output);
    for (band, (&a, &b)) in got.iter().zip(expected).enumerate() {
        assert!(
            (a - b).abs() < 1e-9,
            "case {id}, band {band}, expected {b}, got {a}, heights {:?}",
            e.input.z
        );
    }
    assert_eq!(got.len(), expected.len());
}

fn digits<const N: usize>(mut code: usize, values: &[f64]) -> [f64; N] {
    std::array::from_fn(|_| {
        let v = values[code % values.len()];
        code /= values.len();
        v
    })
}

#[test]
fn exhaustive_ternary_three_by_three_grids() {
    let mut cases = 0;
    // Adjacent cells share edges and one interior vertex. This exposes
    // plateaus, exact contacts, branches, both saddle decisions and loops.
    for id in 0..3usize.pow(9) {
        let z = digits::<9>(id, &[-1., 0., 1.]);
        let input = grid(3, &z, &[NEG, -1., -0.5, 0., 0.5, 1., INF]);
        let expected = grid_bands(&input);
        compare_case(input, &expected, id);
        cases += 1;
    }
    report_cases("3x3 grids with ternary samples", cases);
}

#[test]
fn every_missing_vertex_pattern_on_three_by_three_grid() {
    let mut cases = 0;
    for mask in 0..512 {
        let z: [f64; 9] = std::array::from_fn(|i| {
            if (1 << i) & mask != 0 {
                NAN
            } else {
                [-1., 2., -2., 1., 0., 1., 2., -1., 2.][i]
            }
        });
        let input = grid(3, &z, &[NEG, -0.25, 0., 0.75, INF]);
        let expected = grid_bands(&input);
        compare_case(input, &expected, mask);
        cases += 1;
    }
    report_cases("3x3 grids with missing vertices", cases);
}

#[test]
fn all_ternary_fan_values_and_all_face_masks() {
    let mut cases = 0;
    let points = [[0., 0.], [1., 0.], [1., 1.], [0., 1.], [0.4, 0.625]];
    let faces = [[0, 1, 4], [1, 2, 4], [2, 3, 4], [3, 0, 4]];
    for id in 0..243 {
        let z = digits::<5>(id, &[-1., 0., 1.]);
        for mask in 0..16 {
            let mut t = triangles(&points, &faces, &z, &[NEG, -1., -0.25, 0., 0.25, 1., INF]);
            for i in 0..4 {
                t.mask[i] = ((mask >> i) & 1) as u8
            }
            let expected = triangle_bands(&t);
            compare_case(t, &expected, 16 * id + mask);
            cases += 1;
        }
    }
    report_cases("triangle fans with masked faces", cases);
}

// A fixed seed and integer arithmetic keep failures reproducible across
// machines and Rust versions. No external testing crate is needed.
struct Random(u64);
impl Random {
    fn next(&mut self) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 32) as u32
    }
    fn unit(&mut self) -> f64 {
        self.next() as f64 / 4294967296.
    }
    fn height(&mut self) -> f64 {
        match self.next() % 12 {
            0 => NAN,
            1 => 0.,
            2 => 1.,
            3 => -1.,
            _ => self.unit() * 6. - 3.,
        }
    }
}

#[test]
fn seeded_irregular_triangles_match_the_integrated_linear_field() {
    let mut cases = 0;
    let mut rng = Random(92051);
    for id in 0..400 {
        let mut p = vec![];
        let mut faces = vec![];
        let mut z = vec![];
        for j in 0..5 {
            for i in 0..6 {
                p.push([i as f64 + 0.28 * rng.unit(), j as f64 + 0.28 * rng.unit()]);
                z.push(rng.height());
                if i == 0 || j == 0 {
                    continue;
                }
                let k = j * 6 + i;
                let pair = if rng.next().is_multiple_of(2) {
                    [[k - 7, k - 6, k], [k - 7, k, k - 1]]
                } else {
                    [[k - 7, k - 6, k - 1], [k - 6, k, k - 1]]
                };
                for mut f in pair {
                    if rng.next().is_multiple_of(2) {
                        f.reverse()
                    }
                    faces.push(f);
                }
            }
        }
        for i in (1..faces.len()).rev() {
            faces.swap(i, rng.next() as usize % (i + 1))
        }
        let mut t = triangles(&p, &faces, &z, &[NEG, -1., -0.375, 0., 0.625, 1., INF]);
        for excluded in &mut t.mask {
            *excluded = (rng.next().is_multiple_of(11)) as u8
        }
        let expected = triangle_bands(&t);
        compare_case(t, &expected, id);
        cases += 1;
    }
    report_cases("seeded irregular triangulations", cases);
}

#[test]
fn seeded_masked_grids_match_cell_area_formula() {
    let mut cases = 0;
    let mut rng = Random(1981);
    for id in 0..400 {
        let z: Vec<_> = (0..42).map(|_| rng.height()).collect();
        let g = grid(7, &z, &[NEG, -1., -0.125, 0., 1., 1.75, INF]);
        let expected = grid_bands(&g);
        compare_case(g, &expected, id);
        cases += 1;
    }
    report_cases("seeded masked grids", cases);
}

#[test]
fn affine_isolines_are_on_level_and_have_the_gradient_on_the_left() {
    let mut cases = 0;
    let mut rng = Random(145);
    let levels = [-2., -0.75, 0., 0.5, 1.5, 2.];
    let mut segments = 0;
    for _ in 0..128 {
        let a = rng.unit() * 4. - 2.;
        let b = rng.unit() * 4. - 2.;
        let c = rng.unit() * 2. - 1.;
        let z = [c, a + c, b + c, a + b + c];
        for input in [grid(2, &z, &levels), square(&z, &levels)] {
            let e = solve(input);
            cases += 1;
            for (i, h) in levels.iter().enumerate() {
                for path in paths(&e.output, i) {
                    for &[x, y] in path {
                        near(a * x + b * y + c, *h)
                    }
                    for pair in path.windows(2) {
                        let dx = pair[1][0] - pair[0][0];
                        let dy = pair[1][1] - pair[0][1];
                        assert!(b * dx - a * dy > 0.);
                        segments += 1;
                    }
                }
            }
        }
    }
    assert!(segments > 200);
    report_cases("affine fields on grids and triangles", cases);
}

#[test]
fn affine_changes_to_coordinates_and_values_commute_with_contouring() {
    let z = [-2., 0., 1., 1., -1., 2., 0., 2., -2.];
    let h = [-2., -0.5, 0., 0.5, 2.];
    let original = solve(grid(3, &z, &h));
    let mut input = grid(3, &z, &h);
    for x in &mut input.x {
        *x = 4. * *x + 10.
    }
    for y in &mut input.y {
        *y = 2. * *y - 3.
    }
    for v in input.z.iter_mut().chain(&mut input.levels) {
        *v = 8. * *v - 11.
    }
    let transformed = solve(input);
    let a = original.output;
    let b = transformed.output;
    assert_eq!(
        (a.paths, a.levels, a.rings, a.polygons, a.bands),
        (b.paths, b.levels, b.rings, b.polygons, b.bands)
    );
    for (p, q) in a
        .lines
        .iter()
        .chain(&a.fills)
        .zip(b.lines.iter().chain(&b.fills))
    {
        near(q[0], 4. * p[0] + 10.);
        near(q[1], 2. * p[1] - 3.);
    }
}

// A correct sum of areas can hide a misplaced island. Count signed turns
// around an interior probe using an angle sum, independent of the ray test
// that the kernel uses to attach holes. Check each polygon separately so
// overlap or a hole assigned to the wrong parent cannot cancel out.
fn winding(points: &[Point], probe: Point) -> i32 {
    let angle: f64 = points
        .windows(2)
        .map(|edge| {
            let (x, y) = (edge[0][0] - probe[0], edge[0][1] - probe[1]);
            let (u, v) = (edge[1][0] - probe[0], edge[1][1] - probe[1]);
            (x * v - y * u).atan2(x * u + y * v)
        })
        .sum();
    (angle / std::f64::consts::TAU).round() as i32
}

#[test]
fn filled_polygons_classify_interior_points_by_barycentric_height() {
    let mut cases = 0;
    let mut rng = Random(8132);
    let levels = [NEG, -0.6, -0.15, 0.2, 0.7, INF];
    let mut points = vec![];
    let mut faces = vec![];
    for j in 0..5 {
        for i in 0..5 {
            points.push([i as f64, j as f64]);
            if i > 0 && j > 0 {
                let k = 5 * j + i;
                faces.extend([[k - 6, k - 5, k], [k - 6, k, k - 1]]);
            }
        }
    }
    for _ in 0..40 {
        let z: Vec<_> = points.iter().map(|_| 2. * rng.unit() - 1.).collect();
        let mut input = triangles(&points, &faces, &z, &levels);
        for mask in &mut input.mask {
            *mask = (rng.next().is_multiple_of(9)) as u8
        }
        let e = solve(input);
        cases += 1;
        let o = &e.output;
        for (i, face) in faces.iter().enumerate() {
            for weights in [[0.2, 0.3, 0.5], [0.7, 0.2, 0.1], [0.1, 0.8, 0.1]] {
                let mut probe = [0., 0.];
                let mut height = 0.;
                for (&v, w) in face.iter().zip(weights) {
                    let k = v as usize;
                    probe[0] += points[k][0] * w;
                    probe[1] += points[k][1] * w;
                    height += z[k] * w;
                }
                for (b, pair) in levels.windows(2).enumerate() {
                    let expected = e.input.mask[i] == 0 && pair[0] < height && height <= pair[1];
                    let mut owners = 0;
                    for polygon in span(&o.bands, b) {
                        let n: i32 = span(&o.polygons, polygon)
                            .map(|r| winding(ring(o, r), probe))
                            .sum();
                        assert!(
                            n == 0 || n == 1,
                            "polygon {polygon} winds {n} times around {probe:?}"
                        );
                        owners += n;
                    }
                    assert_eq!(
                        owners,
                        i32::from(expected),
                        "face {i}, band {b}, probe {probe:?}"
                    );
                }
            }
        }
    }
    report_cases("triangle meshes with interior probes", cases);
}
