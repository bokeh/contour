use super::*;

#[test]
fn two_masked_grid_samples_punch_two_distinct_holes() {
    let mut z = [1.; 35];
    z[2 * 7 + 2] = NAN;
    z[2 * 7 + 4] = NAN;
    let e = solve(grid(7, &z, &[0., 2.]));
    assert_eq!(e.output.polygons, [0, 3]);
    assert_eq!(signed_area(ring(&e.output, 0)), 24.);
    for i in [1, 2] {
        near(signed_area(ring(&e.output, i)), -2.)
    }
    check_areas(&e.output, &[20.]);
}

#[test]
fn masked_holes_keep_their_rings_across_the_index_cutoff() {
    for count in [15, 16, 17] {
        let nx = 3 * count + 2;
        let mut z = vec![1.; 5 * nx];
        for i in 0..count {
            z[2 * nx + 2 + 3 * i] = NAN;
        }
        let e = solve(grid(nx, &z, &[-1., 0., 2., 3.]));
        let o = &e.output;
        assert_eq!(o.bands, [0, 0, 1, 1]);
        assert_eq!(o.polygons, [0, count as u32 + 1]);
        assert_eq!(ring(o, 0).len(), 2 * (nx - 1) + 9);
        for i in 0..count {
            let x = (2 + 3 * i) as f64;
            assert_eq!(
                ring(o, i + 1),
                [[x, 1.], [x - 1., 2.], [x, 3.], [x + 1., 2.], [x, 1.]]
            );
        }
        check_areas(o, &[0., (4 * (nx - 1) - 2 * count) as f64, 0.]);
    }
}

#[test]
fn explicit_mesh_with_a_bore_keeps_an_interior_ring() {
    let p = [
        [0., 0.],
        [4., 0.],
        [4., 4.],
        [0., 4.],
        [1., 1.],
        [3., 1.],
        [3., 3.],
        [1., 3.],
    ];
    let f = [
        [0, 1, 5],
        [0, 5, 4],
        [1, 2, 6],
        [1, 6, 5],
        [2, 3, 7],
        [2, 7, 6],
        [3, 0, 4],
        [3, 4, 7],
    ];
    let e = solve(triangles(&p, &f, &[1.; 8], &[0., 2.]));
    assert_eq!(e.output.rings, [0, 5, 10]);
    assert_eq!(e.output.polygons, [0, 2]);
    near(signed_area(ring(&e.output, 0)), 16.);
    near(signed_area(ring(&e.output, 1)), -4.);
    check_areas(&e.output, &[12.]);

    // Each coordinate is finite, but adding two endpoints to locate the
    // hole can overflow. Stretch one axis at a time so cell areas stay finite.
    for axis in 0..2 {
        let shifted = p.map(|mut point| {
            point[axis] = 1e308 + point[axis] * 1e294;
            point
        });
        let translated = solve(triangles(&shifted, &f, &[1.; 8], &[0., 2.]));
        assert_eq!(translated.output.rings, e.output.rings);
        assert_eq!(translated.output.polygons, e.output.polygons);
    }
}

// In these examples ContourPy can return a single self-touching
// exterior with the same net area. Require separate rings at the contact.
fn assert_touching_hole(o: &Output, contact: Point, outer: f64, hole: f64) {
    assert_eq!(o.polygons, [0, 2]);
    let a = ring(o, 0);
    let b = ring(o, 1);
    near(signed_area(a), outer);
    near(signed_area(b), -hole);
    let shared: Vec<_> = a[..a.len() - 1]
        .iter()
        .copied()
        .filter(|p| b.contains(p))
        .collect();
    assert_eq!(shared, [contact]);
}

#[test]
fn regression_masked_corner_cut_touches_rim() {
    let mut z = [1.; 25];
    z[7] = NAN;
    let e = solve(grid(5, &z, &[0., 2.]));
    assert_touching_hole(&e.output, [2., 0.], 16., 2.);
}

#[test]
fn regression_exact_threshold_hole_touches_rim() {
    let e = solve(grid(3, &[1., 1., 1., 1., -1., 1., 1., 0., 1.], &[0., 2.]));
    assert_touching_hole(&e.output, [1., 2.], 4., 0.75);
}

#[test]
fn a_hole_touching_any_corner_survives_midpoint_rounding() {
    for corner in [0, 2, 6, 8] {
        let mut z = [0.1 + 0.2; 9];
        z[4] = 0.;
        z[corner] = 0.3;
        let e = solve(grid(3, &z, &[0.3, 1.]));
        let contact = [(corner % 3) as f64, (corner / 3) as f64];
        assert_touching_hole(&e.output, contact, 4., 2.5);
    }
}

#[test]
fn a_hole_can_run_close_to_a_sloping_shell_edge() {
    let a = 0.1 + 0.2;
    let mut z = [a; 12];
    z[3] = 1.;
    z[6] = 0.;
    let e = solve(grid(4, &z, &[0.3, a]));
    assert_eq!(e.output.polygons, [0, 2]);
    near(signed_area(ring(&e.output, 0)), 5.5);
    near(signed_area(ring(&e.output, 1)), -2.);
}

#[test]
fn masked_holes_survive_translation_by_a_large_offset() {
    let offset = 2_f64.powi(52);
    for count in [1, 16] {
        let ny = 3 * count + 2;
        let mut z = vec![1.; 5 * ny];
        for i in 0..count {
            z[5 * (2 + 3 * i) + 3] = NAN;
        }
        // Every diamond touches the right edge. Adjacent x coordinates
        // are consecutive floats, so none of its midpoints is exact.
        let mut input = grid(5, &z, &[0., 2.]);
        for x in &mut input.x {
            *x += offset;
        }
        let e = solve(input);
        assert_eq!(e.output.polygons, [0, count as u32 + 1]);
        check_areas(&e.output, &[(4 * (ny - 1) - 2 * count) as f64]);
    }
}

#[test]
fn masked_center_splits_four_islands_meeting_at_points() {
    let mut z = [1.; 9];
    z[4] = NAN;
    let e = solve(grid(3, &z, &[0., 2.]));
    assert_eq!(e.output.bands, [0, 4]);
    assert_eq!(e.output.polygons, [0, 1, 2, 3, 4]);
    for i in 0..4 {
        near(signed_area(ring(&e.output, i)), 0.5)
    }
}

#[test]
fn closed_isoline_is_a_hole_in_the_neighboring_band() {
    let mut z = [0.; 9];
    z[4] = 2.;
    let e = solve(grid(3, &z, &[NEG, 1., INF]));
    let high = paths(&e.output, 1)[0];
    assert_eq!(high.first(), high.last());
    near(signed_area(high), 0.5);
    assert_eq!(e.output.polygons, [0, 2, 3]);
    near(signed_area(ring(&e.output, 1)), -0.5);
    check_areas(&e.output, &[3.5, 0.5]);
    for edge in high.windows(2) {
        assert!(ring(&e.output, 1)
            .windows(2)
            .any(|pair| pair == [edge[1], edge[0]]));
        assert!(ring(&e.output, 2).windows(2).any(|pair| pair == edge));
    }
}

#[test]
fn full_extraction_keeps_an_island_and_its_hole_inside_an_outer_hole() {
    let z: Vec<_> = (0_i32..9)
        .flat_map(|j| {
            (0_i32..9).map(move |i| match (i - 4).abs().max((j - 4).abs()) {
                0 | 2 => -1.,
                _ => 1.,
            })
        })
        .collect();
    let e = solve(grid(9, &z, &[0., 2.]));
    assert_eq!(e.output.bands, [0, 2]);
    assert_eq!(e.output.polygons, [0, 2, 4]);
    let inner = signed_area(ring(&e.output, 0));
    let outer = signed_area(ring(&e.output, 2));
    assert!(inner > 0. && inner < outer);
}

#[test]
fn a_pinch_vertex_can_merge_oppositely_directed_lines() {
    let e = solve(triangles(
        &[[0., 0.], [1., 0.], [0., 1.], [-1., 0.], [0., -1.]],
        &[[0, 1, 2], [0, 3, 4]],
        &[0., -1., 1., -1., 1.],
        &[0.],
    ));
    assert_eq!(paths(&e.output, 0), [&[[0.5, 0.5], [0., 0.], [-0.5, -0.5]]]);
}
