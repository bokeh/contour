use super::*;
use crate::tests::*;
use crate::{Engine, Layers, Point};

// Match crossings to the bottom, right, top and left sides of the unit
// square, or to the three sides of a unit right triangle in CCW order.
fn sides(e: &Engine, midpoints: &[Point]) -> Vec<(usize, usize)> {
    let index = |id: u32| {
        midpoints
            .iter()
            .position(|&p| p == e.mesh.points[id])
            .unwrap()
    };
    let mut pairs: Vec<_> = e.cuts[1]
        .iter()
        .map(|&(a, b)| (index(a), index(b)))
        .collect();
    pairs.sort();
    pairs
}

#[test]
fn all_sixteen_square_patterns_have_the_expected_directed_chords() {
    // Bits go counterclockwise from the lower left. Entries are ordered
    // pairs of sides, with the high region on the left of each segment.
    let expected: [&[(usize, usize)]; 16] = [
        &[],
        &[(0, 3)],
        &[(1, 0)],
        &[(1, 3)],
        &[(2, 1)],
        &[(0, 3), (2, 1)],
        &[(2, 0)],
        &[(2, 3)],
        &[(3, 2)],
        &[(0, 2)],
        &[(1, 0), (3, 2)],
        &[(1, 2)],
        &[(3, 1)],
        &[(0, 1)],
        &[(3, 0)],
        &[],
    ];
    let area = [
        0., 0.125, 0.125, 0.5, 0.125, 0.25, 0.5, 0.875, 0.125, 0.5, 0.25, 0.875, 0.5, 0.875, 0.875,
        1.,
    ];
    for (mask, &pairs) in expected.iter().enumerate() {
        let z = [0, 1, 3, 2].map(|i| if mask & (1 << i) != 0 { 1. } else { -1. });
        let e = solve(grid(2, &z, &[NEG, 0., INF]));
        assert_eq!(
            sides(&e, &[[0.5, 0.], [1., 0.5], [0.5, 1.], [0., 0.5]]),
            pairs,
            "mask {mask}"
        );
        check_areas(&e.output, &[1. - area[mask], area[mask]]);
    }
}

#[test]
fn all_eight_triangle_patterns_match_in_every_vertex_order() {
    let expected: [&[(usize, usize)]; 8] = [
        &[],
        &[(0, 2)],
        &[(1, 0)],
        &[(1, 2)],
        &[(2, 1)],
        &[(0, 1)],
        &[(2, 0)],
        &[],
    ];
    let area = [0., 0.125, 0.125, 0.375, 0.125, 0.375, 0.375, 0.5];
    for (mask, &pairs) in expected.iter().enumerate() {
        let z = [0, 1, 2].map(|i| if mask & (1 << i) != 0 { 1. } else { -1. });
        for face in [
            [0, 1, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
            [1, 0, 2],
            [0, 2, 1],
        ] {
            let e = solve(triangles(
                &[[0., 0.], [1., 0.], [0., 1.]],
                &[face],
                &z,
                &[NEG, 0., INF],
            ));
            assert_eq!(
                sides(&e, &[[0.5, 0.], [0.5, 0.5], [0., 0.5]]),
                pairs,
                "mask {mask}, face {face:?}"
            );
            check_areas(&e.output, &[0.5 - area[mask], area[mask]]);
        }
    }
}

#[test]
fn saddle_connectivity_follows_the_cell_mean_and_ties_go_low() {
    for (high, low, below, above) in [(2., -1., 2, 1), (1., -2., 1, 2), (1., -1., 1, 2)] {
        for z in [[high, low, low, high], [low, high, high, low]] {
            let e = solve(grid(2, &z, &[NEG, 0., INF]));
            assert_eq!(e.output.bands, [0, below, below + above]);
            assert_eq!(paths(&e.output, 1).len(), 2);
        }
    }
}

#[test]
fn saddle_ties_at_nonzero_levels_survive_a_change_of_units() {
    for (a, b, level) in [
        (0.7, 1.7, 0.6),
        (7., 17., 6.),
        (f64::MAX, f64::MAX, f64::MAX / 2.),
    ] {
        for z in [
            [a, 0., 0., b],
            [0., a, b, 0.],
            [b, 0., 0., a],
            [0., b, a, 0.],
        ] {
            for (h, below) in [(level.next_down(), 2), (level, 1), (level.next_up(), 1)] {
                let e = solve(grid(2, &z, &[NEG, h, INF]));
                assert_eq!(e.output.bands, [0, below, 3], "z={z:?}, h={h}");
            }
        }
    }
}

#[test]
fn saddle_keeps_small_residuals_when_opposite_extremes_cancel() {
    // The large corners cancel and 0.1 is exactly four times the level.
    // Only the remaining corner decides which side connects.
    let z = [0.1, 1e-20, -1e20, 1e20];
    let e = solve(grid(2, &z, &[NEG, 0.025, INF]));
    assert_eq!(e.output.bands, [0, 2, 3]);
}

#[test]
fn saddle_preserves_a_level_much_smaller_than_the_corners() {
    let z = [1., -1., -1., 1.];
    let e = solve(grid(2, &z, &[NEG, -1e-17, INF]));
    assert_eq!(e.output.bands, [0, 2, 3]);
    assert_eq!(
        sides(&e, &[[0.5, 0.], [1., 0.5], [0.5, 1.], [0., 0.5]]),
        [(0, 1), (2, 3)]
    );
}

#[test]
fn a_saddle_mean_above_the_level_does_not_round_to_a_tie() {
    for (low, high) in [(0., f64::from_bits(1)), (1., 1_f64.next_up())] {
        let e = solve(grid(2, &[high, low, low, high], &[low]));
        assert!(e.output.lines.is_empty(), "low={low}, high={high}");
    }
}

#[test]
fn a_saddle_mean_preserves_small_terms_across_large_cancellation() {
    let epsilon = 2_f64.powi(-60);
    let e = solve(grid(2, &[epsilon, -1., -epsilon / 2., 1.], &[NEG, 0., INF]));
    assert_eq!(e.output.bands, [0, 2, 3]);
}

#[test]
fn compensated_corner_sum_keeps_the_residual_in_every_order() {
    let epsilon = 2_f64.powi(-60);
    let values = [epsilon, -1., -epsilon / 2., 1.];
    for a in 0..4 {
        for b in 0..4 {
            for c in 0..4 {
                for d in 0..4 {
                    let indices = [a, b, c, d];
                    if (0..4).all(|i| (i + 1..4).all(|j| indices[i] != indices[j])) {
                        assert_eq!(compensated_sum(indices.map(|i| values[i])), epsilon / 2.);
                    }
                }
            }
        }
    }
}

#[test]
fn coincident_middle_rows_preserve_the_uncancelled_boundary() {
    for (offset, high, low) in [
        (0., 1e-20, -1e20),
        (1.7e12, 1e-5, -9999.),
        (0., 1e-5, -9999.),
    ] {
        for reversed in [false, true] {
            let mut input = grid(2, &[-0.5, -0.5, high, high, low, low], &[-1., 0.]);
            input.y = vec![offset, offset + 1., offset + 2.];
            if reversed {
                input.y.reverse();
                input.z.reverse();
            }
            let e = solve(input);
            let area = if offset != 0. {
                1.
            } else {
                0.5 / (0.5 + high) + 1. / (high - low)
            };
            check_areas(&e.output, &[area]);
        }
    }
}

#[test]
fn crossings_coincident_with_branch_vertices_cancel_zero_width_bands() {
    for (offset, h) in [(0., 1e-20), (1.7e12, 1e-4)] {
        for y in [vec![0., 1., 2.], vec![2., 1., 0.]] {
            let mut input = grid(3, &[-1., h, -1., -1., 1., -1., -1., h, -1.], &[0., h]);
            input.x = vec![offset, offset + 1., offset + 2.];
            input.y = y;
            let mut e = solve(input);
            assert!(e.output.fills.is_empty(), "offset={offset}, h={h}");
            assert!(!e.mesh.aliases.is_empty());
            e.input.z = vec![0., 1., 2., 0., 1., 2., 0., 1., 2.];
            e.input.levels = vec![0.5, 1.5];
            compute(&mut e, Layers::Both);
            assert!(e.mesh.aliases.is_empty());
        }
    }
}

#[test]
fn nearly_equal_levels_trace_all_ternary_three_by_three_fields() {
    let mut cases = 0;
    for (offset, h) in [(0., 1e-20), (1.7e12, 1e-4)] {
        for y in [vec![0., 1., 2.], vec![2., 1., 0.]] {
            let mut input = grid(3, &[0.; 9], &[0., h]);
            input.x = vec![offset, offset + 1., offset + 2.];
            input.y = y;
            let mut e = Engine {
                input,
                ..Engine::default()
            };
            for values in [[-1., h, 1.], [-1., h, h.next_up()]] {
                for pattern in 0..3_u32.pow(9) {
                    let mut digits = pattern;
                    for z in &mut e.input.z {
                        *z = values[(digits % 3) as usize];
                        digits /= 3;
                    }
                    assert_eq!(
                        e.compute(Layers::Both),
                        Ok(()),
                        "offset={offset}, h={h}, pattern={pattern}, z={:?}",
                        e.input.z
                    );
                    validate_structure(&e.output, e.input.levels.len(), Layers::Both);
                    cases += 1;
                }
            }
        }
    }
    report_cases("3x3 grids with nearly equal levels", cases);
}

#[test]
fn original_sliver_triangle_does_not_become_an_orphan_hole() {
    let points = [
        [0., 0.],
        [41. * 2_f64.powi(-56), 55. * 2_f64.powi(-57)],
        [1.5, 1.],
    ];
    for face in [
        [0, 1, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
        [1, 0, 2],
        [0, 2, 1],
    ] {
        let mut engine = Engine {
            input: triangles(&points, &[face], &[1.; 3], &[0., 2.]),
            ..Engine::default()
        };
        assert_eq!(engine.compute(Layers::Fills), Ok(()), "face={face:?}");
    }
}

#[test]
fn overflowing_ring_area_is_reported_instead_of_losing_the_fill() {
    let axis: Vec<_> = (0..4).map(|i| i as f64 * 9e153).collect();
    let mut input = grid(4, &[1.; 16], &[0., 2.]);
    input.x = axis.clone();
    input.y = axis;
    let mut engine = Engine {
        input,
        ..Engine::default()
    };
    assert_eq!(engine.compute(Layers::Fills), Err(Error::DegenerateCell));
}

#[test]
fn underflowing_ring_area_is_reported_instead_of_losing_the_fill() {
    let side = 2_f64.powi(-537);
    let mut input = grid(2, &[0., 1., 0., 1.], &[NEG, 0.25, INF]);
    input.x = vec![0., side];
    input.y = vec![0., side];
    let mut engine = Engine {
        input,
        ..Engine::default()
    };
    assert_eq!(engine.compute(Layers::Fills), Err(Error::DegenerateCell));
}

#[test]
fn explicit_diagonal_controls_saddle_connectivity() {
    let z = [1., -1., -1., 1.];
    let levels = [NEG, 0., INF];
    let high = solve(square(&z, &levels));
    let mut t = square(&z, &levels);
    t.faces = vec![[0, 1, 2], [1, 3, 2]];
    let low = solve(t);
    check_areas(&high.output, &[0.25, 0.75]);
    check_areas(&low.output, &[0.75, 0.25]);
    assert_eq!(high.output.bands, [0, 2, 3]);
    assert_eq!(low.output.bands, [0, 1, 3]);
}

#[test]
fn opposite_extremes_interpolate_without_infinite_differences() {
    let m = f64::MAX;
    let e = solve(grid(2, &[-m, m, -m, m], &[NEG, -m / 2., 0., m / 2., INF]));
    for (i, x) in [0.25, 0.5, 0.75].into_iter().enumerate() {
        assert_eq!(paths(&e.output, i + 1), [&[[x, 1.], [x, 0.]]]);
    }
    check_areas(&e.output, &[0.25; 4]);
}

#[test]
fn tiny_nonzero_weight_is_preserved_near_a_vertex() {
    let t = 2.0_f64.powi(-60);
    let e = solve(grid(2, &[0., 1., 0., 1.], &[t]));
    // The long way round the edge can round 1-t to 1. Subtracting that
    // result from 1 would silently erase the short interpolation weight.
    assert_eq!(paths(&e.output, 0), [&[[t, 1.], [t, 0.]]]);
}

#[test]
fn crossing_growth_leaves_the_vertex_buffer_unchanged() {
    let z = [0., 1., 0., 1.];
    for input in [grid(2, &z, &[NEG, INF]), square(&z, &[NEG, INF])] {
        let mut e = solve(input);
        let capacity = e.mesh.points.local.vertices.capacity();
        let vertices = e.mesh.points.local.vertices.as_ptr();
        e.input.levels = (1..64).map(|i| f64::from(i) / 64.).collect();
        compute(&mut e, Layers::Both);
        assert!(e.mesh.points.len() > capacity);
        assert_eq!(e.mesh.points.local.vertices.capacity(), capacity);
        assert_eq!(e.mesh.points.local.vertices.as_ptr(), vertices);
    }
}

#[test]
fn each_frame_reuses_the_crossing_buffer_and_restarts_its_ids() {
    let mut e = solve(grid(2, &[0., 1., 0., 1.], &[0.25, 0.5]));
    let crossings = e.mesh.points.crossings.as_ptr();
    assert_eq!(e.mesh.points.len(), 8);

    e.input.levels = vec![NEG, INF];
    compute(&mut e, Layers::Both);
    assert!(e.mesh.points.crossings.is_empty());
    check_areas(&e.output, &[1.]);

    // The line joins an original vertex to the first new crossing.
    e.input.z = vec![0., 1., -1., 1.];
    e.input.levels = vec![NEG, 0., INF];
    compute(&mut e, Layers::Both);
    assert_eq!(e.mesh.points.crossings.as_ptr(), crossings);
    assert_eq!(e.mesh.points.len(), 5);
    assert_eq!(e.cuts[1], [(4, 0)]);
    assert_eq!(paths(&e.output, 1), [&[[0.5, 1.], [0., 0.]]]);
    check_areas(&e.output, &[0.25, 0.75]);
}

#[test]
fn a_shared_edge_has_one_intersection_id_per_threshold() {
    let mut e = solve(square(&[0., 4., 0., 4.], &[0., 1., 2., 3., 4.]));
    let edge = e.mesh.points.local.cells[0].edges[2];
    let n = e.mesh.points.len();
    let field = Field {
        z: &e.input.z,
        levels: &e.input.levels,
    };
    for i in 0..4 {
        let id = e.mesh.hit(&field, 0, 3, edge, i);
        assert_eq!(e.mesh.hit(&field, 3, 0, edge, i), id);
        if i == 0 {
            assert_eq!(id, 0)
        } else {
            assert_eq!(id, e.mesh.hits[edge as usize] + i as u32);
            assert_eq!(e.mesh.points[id], [i as f64 / 4.; 2]);
            assert_eq!(
                e.cuts[i]
                    .iter()
                    .filter(|&&(a, b)| a == id || b == id)
                    .count(),
                2
            );
        }
    }
    assert_eq!(e.mesh.points.len(), n);
}

#[test]
fn neighboring_triangles_join_into_one_high_on_left_path() {
    let e = solve(square(&[0., 1., 0., 1.], &[0.25, 0.75]));
    assert_eq!(
        paths(&e.output, 0),
        [&[[0.25, 1.], [0.25, 0.25], [0.25, 0.]]]
    );
    assert_eq!(
        paths(&e.output, 1),
        [&[[0.75, 1.], [0.75, 0.75], [0.75, 0.]]]
    );
    check_areas(&e.output, &[0.5]);
}

#[test]
fn exact_vertex_hit_is_shared_by_every_incident_edge() {
    let e = solve(grid(3, &[-2., -1., 0., -1., 0., 1., 0., 1., 2.], &[0.]));
    assert_eq!(paths(&e.output, 0), [&[[0., 2.], [1., 1.], [2., 0.]]]);
    assert_eq!(e.mesh.points.len(), 9);
    assert!(e.cuts[0].iter().all(|&(a, b)| a != b && (a == 4 || b == 4)));
}

#[test]
fn touching_a_local_extremum_does_not_draw_a_dot() {
    for sign in [1., -1.] {
        let mut z = [sign; 9];
        z[4] = 0.;
        let e = solve(grid(3, &z, &[NEG, 0., INF]));
        assert!(e.output.lines.is_empty());
        let expected = if sign > 0. { [0., 4.] } else { [4., 0.] };
        check_areas(&e.output, &expected);
    }
}

#[test]
fn a_constant_plateau_belongs_only_to_the_lower_band() {
    for input in [
        grid(2, &[1.; 4], &[0., 1., 2.]),
        square(&[1.; 4], &[0., 1., 2.]),
    ] {
        let e = solve(input);
        assert!(e.output.lines.is_empty());
        assert_eq!(e.output.bands, [0, 1, 1]);
        check_areas(&e.output, &[1., 0.]);
    }
}

#[test]
fn opposite_strokes_on_a_flat_shared_edge_draw_once_and_cancel_for_fills() {
    let e = solve(square(&[0., 1., 1., 0.], &[NEG, 0., INF]));
    assert_eq!(paths(&e.output, 1).len(), 1);
    let line = paths(&e.output, 1)[0];
    assert_eq!(line.len(), 2);
    assert!(line.contains(&[0., 0.]) && line.contains(&[1., 1.]));
    assert_eq!(e.output.rings, [0, 5]);
    check_areas(&e.output, &[0., 1.]);
}

#[test]
fn both_ends_of_a_boundary_edge_can_require_clipping() {
    let e = solve(grid(2, &[-1., 3., -1., 3.], &[0., 2.]));
    let r = ring(&e.output, 0);
    assert_eq!(r.len(), 5);
    for p in [[0.25, 0.], [0.75, 0.], [0.75, 1.], [0.25, 1.]] {
        assert!(r.contains(&p))
    }
    check_areas(&e.output, &[0.5]);
}

#[test]
fn unbounded_intervals_cover_the_mesh_without_artificial_strokes() {
    let e = solve(grid(2, &[-3., 5., -3., 5.], &[NEG, -1., 1., INF]));
    assert_eq!(e.output.levels, [0, 0, 1, 2, 2]);
    check_areas(&e.output, &[0.25, 0.25, 0.5]);
}

#[test]
fn domain_boundary_alone_closes_a_band() {
    let e = solve(grid(3, &[1.; 9], &[-2., -1., 2., 3.]));
    assert!(e.cuts.iter().all(Vec::is_empty));
    assert_eq!(e.output.bands, [0, 0, 1, 1]);
    assert_eq!(e.output.rings, [0, 9]);
    check_areas(&e.output, &[0., 4., 0.]);
}

#[test]
fn disconnected_plateaus_skip_irrelevant_boundaries_in_empty_intervals() {
    let points = [[0., 0.], [1., 0.], [0., 1.], [2., 0.], [3., 0.], [2., 1.]];
    let faces = [[0, 1, 2], [3, 4, 5]];
    let levels: Vec<_> = (-256..=256).map(|i| f64::from(i) / 16.).collect();
    let z = [0.25, 0.25, 0.25, 2.25, 2.25, 2.25];
    let mut e = Engine {
        input: triangles(&points, &faces, &z, &levels),
        ..Engine::default()
    };
    let mut limits = Limits {
        max_vertices: 8,
        max_edges: 5,
        max_levels: levels.len(),
    };
    e.set_limits(limits);
    compute(&mut e, Layers::Lines);
    assert!(e.mesh.boundary_spans.is_empty());
    assert_eq!(e.mesh.boundary_visits, 0);
    assert_eq!(e.compute(Layers::Fills), Err(Error::EdgeLimit));
    assert!(e.trace.links_are_clear());
    limits.max_edges = 6;
    e.set_limits(limits);
    compute(&mut e, Layers::Both);
    assert!(e.cuts.iter().all(Vec::is_empty));
    let mut expected = vec![0.; levels.len() - 1];
    for value in [0.25, 2.25] {
        expected[levels.partition_point(|&h| h < value) - 1] = 0.5;
    }
    check_areas(&e.output, &expected);
    let lower = levels.partition_point(|&h| h < 0.25);
    let upper = levels.partition_point(|&h| h < 2.25);
    let mut offsets = vec![0; levels.len()];
    offsets[lower..upper].fill(1);
    offsets[upper..].fill(2);
    assert_eq!(e.output.bands, offsets);
    assert_eq!(e.output.polygons, [0, 1, 2]);
    assert_eq!(e.output.rings, [0, 4, 8]);
    assert_eq!(e.mesh.boundary_visits, 6);

    for z in [
        [-4., -4., -4., 4., 4., 4.],
        [4., 4., 4., -4., -4., -4.],
        [NAN, 0.25, 0.25, 2.25, 2.25, 2.25],
    ] {
        e.input.z.copy_from_slice(&z);
        compute(&mut e, Layers::Both);
        assert_eq!(
            e.output,
            solve(triangles(&points, &faces, &z, &levels)).output
        );
        assert_eq!(e.mesh.boundary_visits, if z[0].is_nan() { 3 } else { 6 });
    }
}

#[test]
fn outside_bands_do_not_visit_or_charge_domain_boundaries() {
    let mut e = Engine {
        input: grid(3, &[1.; 9], &[-4., -3., -2., -1., 0.]),
        ..Engine::default()
    };
    e.set_limits(Limits {
        max_edges: 0,
        max_vertices: 0,
        ..Limits::default()
    });
    for levels in [vec![-4., -3., -2., -1., 0.], vec![2., 3., 4., 5., 6.]] {
        e.input.levels = levels;
        compute(&mut e, Layers::Fills);
        assert_eq!(e.output.bands, [0, 0, 0, 0, 0]);
        assert!(e.output.fills.is_empty());
        assert_eq!(e.mesh.boundary_visits, 0);
    }
}

#[test]
fn overlapping_boundary_spans_preserve_bands_and_shared_limit_budgets() {
    let points = [
        [0., 0.],
        [1., 0.],
        [0., 1.],
        [2., 0.],
        [3., 0.],
        [2., 1.],
        [4., 0.],
        [5., 0.],
        [4., 1.],
    ];
    let faces = [[0, 1, 2], [3, 4, 5], [6, 7, 8]];
    let z = [1.25, 1.25, 1.25, 0., 4., 0., 3.25, 3.25, 3.25];
    let levels = [0., 1., 2., 3., 4., 5.];
    let mut e = Engine {
        input: triangles(&points, &faces, &z, &levels),
        ..Engine::default()
    };
    let mut limits = Limits {
        max_edges: 17,
        ..Limits::default()
    };
    e.set_limits(limits);
    assert_eq!(e.compute(Layers::Fills), Err(Error::EdgeLimit));
    limits.max_edges = 18;
    e.set_limits(limits);
    compute(&mut e, Layers::Fills);
    check_areas(&e.output, &[7. / 32., 21. / 32., 3. / 32., 17. / 32., 0.]);
    assert_eq!(e.output.bands, [0, 1, 3, 4, 6, 6]);
    assert_eq!(e.mesh.boundary_visits, 14);

    e.mesh.prepare_bands(levels.len());
    let order: [&[usize]; 5] = [&[3, 4], &[0, 1, 2, 3, 4], &[3, 4], &[3, 4, 6, 7, 8], &[]];
    for (i, expected) in order.iter().enumerate() {
        e.mesh.advance_band(i + 1);
        let got: Vec<_> = e
            .mesh
            .active_boundary
            .iter()
            .map(|span| span.edge)
            .collect();
        assert_eq!(&got, expected);
    }
}

#[test]
fn rounding_near_a_vertex_cannot_move_a_crossing_outside_the_triangle() {
    let h = 2.5_f64.next_down();
    let e = solve(triangles(
        &[[1.5, 0.], [1.75, 0.], [1.5, 1.]],
        &[[0, 1, 2]],
        &[2.5, 0., 0.],
        &[h, 3.],
    ));
    let path = paths(&e.output, 0)[0];
    assert_eq!(path.len(), 2);
    assert!(path.iter().all(|p| p[0] == 1.5));
    // The representable x coordinates coincide, so the sliver has zero area.
    assert!(e.output.fills.is_empty());
}

#[test]
fn independently_rounded_crossings_cannot_create_a_spurious_hole() {
    // Both crossings are within two representable steps of the peak.
    // Even rounding to the nearest coordinates reverses their winding.
    let points = [[1., 1.], [3.8, 2.2], [4.2, 2.8]];
    for face in [[0, 1, 2], [2, 0, 1], [2, 1, 0]] {
        let e = solve(triangles(
            &points,
            &[face],
            &[1., 0., 0.],
            &[1_f64.next_down(), 2.],
        ));
        assert_eq!(paths(&e.output, 0)[0].len(), 2);
        assert!(e.output.fills.is_empty());
    }
}

#[test]
fn interpolation_handles_coordinate_differences_that_overflow() {
    let m = f64::MAX;
    assert_eq!(interpolate(-m, m, 0.5, 0.5), 0.);
    assert_eq!(interpolate(m, -m, 0.5, 0.5), 0.);
    near(interpolate(-m, m, 0.25, 0.75), m / 2.);
}

#[test]
fn short_edges_at_large_offsets_keep_their_constant_coordinate() {
    let x = 1_700_000_000_000.;
    for t in [0.2, 0.5, 0.9, 1_f64.next_down()] {
        assert_eq!(interpolate(x, x, 1. - t, t), x);
        assert_eq!(interpolate(x, x + 1., 1. - t, t), x + t);
        assert_eq!(interpolate(x + 1., x, t, 1. - t), x + t);
    }
}
