use super::*;
use crate::tests::*;
use crate::wasm::{levels, run, setup, ENGINE};
use crate::Layers;
use std::collections::BTreeSet;

#[test]
fn rectilinear_grid_matches_expanded_coordinates_for_every_mask() {
    let mut cases = 0;
    // A 4 x 4 grid includes a cell with neighbors on all four sides.
    let mut axes = grid(4, &[0.; 16], &[0.5]);
    axes.x = vec![-3., 1., 1.5, 9.];
    axes.y = vec![0., 2., 3., 8.];
    let mut full = grid(4, &axes.z, &axes.levels);
    full.x = axes.x.repeat(4);
    full.y = axes.y.iter().flat_map(|&y| [y; 4]).collect();
    assert!(can_build_rectilinear(&axes, axes.z.len()));
    assert!(!can_build_rectilinear(&full, full.z.len()));
    let (mut direct, mut general) = (Mesh::default(), Mesh::default());
    for mask in 0..=u16::MAX {
        for (i, z) in axes.z.iter_mut().enumerate() {
            *z = if mask & (1 << i) == 0 { 0. } else { NAN };
        }
        full.z.copy_from_slice(&axes.z);
        direct.build(&axes).unwrap();
        general.build(&full).unwrap();
        assert_eq!(
            direct.points.local, general.points.local,
            "mask {mask:#06x}"
        );
        assert_eq!(direct.hits.len(), general.hits.len());
        cases += 1;
    }
    report_cases("4x4 grid topology with missing vertices", cases);
}

#[test]
fn unsupported_axes_use_the_general_builder() {
    let mut input = grid(3, &[0.; 6], &[0.5]);
    for x in [
        [2., 1., 0.],
        [0., 1., 1.],
        [0., 1., NAN],
        [0., 1., INF],
        [-f64::MAX, 1e308, f64::MAX],
    ] {
        input.x = x.to_vec();
        assert!(!can_build_rectilinear(&input, input.z.len()));
    }
    input.x = vec![0., 1., 2.];
    input.y = vec![0., 0., 0., 1., 1., 1.];
    assert!(!can_build_rectilinear(&input, input.z.len()));
    assert!(!can_build_rectilinear(&grid(2, &[0.; 6], &[0.5]), 6));
}

#[test]
fn extreme_axis_steps_still_validate_only_active_cells() {
    for (dx, dy) in [(1e-200, 1e-200), (1e308, 1.)] {
        let mut input = grid(3, &[0.; 6], &[0.5]);
        input.x = vec![-dx, 0., 1.];
        input.y = vec![0., dy];
        let mut mesh = Mesh::default();
        assert_eq!(mesh.build(&input), Err(Error::DegenerateCell));
        assert!(!mesh.points.local.complete);
        input.z[0] = NAN;
        input.z[3] = NAN;
        mesh.build(&input).unwrap();
        assert_eq!(mesh.points.local.cells.len(), 1);
    }
}

#[test]
fn grid_edge_namespaces_do_not_collide() {
    let mut e = Edges::new(12, 4, 0);
    let horizontal = e.index(4, 5, 0).unwrap();
    let vertical = e.index(4, 8, 4).unwrap();
    let diagonal = e.index(5, 8, 4).unwrap();
    assert_eq!([horizontal, vertical, diagonal], [4, 16, 28]);
    assert_eq!(e.index(5, 4, 4), Ok(horizontal));
    assert_eq!(e.index(8, 4, 3), Ok(vertical));
    assert_eq!(e.direction[horizontal as usize], 0);
    assert_eq!(e.direction[diagonal as usize], 1);
}

#[test]
fn triangle_edge_lookup_survives_many_neighbors() {
    let mut e = Edges::new(130, 0, 128);
    let ids: Vec<_> = (1..130).map(|j| e.index(0, j, 0).unwrap()).collect();
    assert_eq!(ids.iter().collect::<BTreeSet<_>>().len(), 129);
    for (i, &id) in ids.iter().enumerate() {
        assert_eq!(e.index(i as u32 + 1, 0, 0), Ok(id));
    }
    assert!(e.direction.iter().all(|&d| d == 0));
}

#[test]
fn shared_diagonals_are_internal_and_have_one_id() {
    let e = solve(square(&[1.; 4], &[0., 2.]));
    let m = e.mesh;
    assert_eq!(m.points.local.cells.len(), 2);
    assert_eq!(
        m.points.local.cells[0].edges[2],
        m.points.local.cells[1].edges[0]
    );
    assert_eq!(m.hits.len(), 5);
    let boundary: BTreeSet<_> = m
        .points
        .local
        .boundary
        .iter()
        .map(|&(a, b, _)| (a, b))
        .collect();
    assert_eq!(boundary, BTreeSet::from([(0, 1), (1, 3), (3, 2), (2, 0)]));
}

#[test]
fn opposite_winding_is_normalized_without_mutating_faces() {
    let mut input = square(&[0., 1., 0., 1.], &[0., 0.5, 1.]);
    input.faces[1].reverse();
    let original = input.faces.clone();
    let e = solve(input);
    assert_eq!(e.input.faces, original);
    assert_eq!(e.mesh.points.local.cells[1].vertices(), [0, 3, 2]);
    check_areas(&e.output, &[0.5, 0.5]);
}

#[test]
fn one_missing_corner_preserves_the_other_three_in_every_orientation() {
    for missing in 0..4 {
        let mut z = [1.; 4];
        z[missing] = NAN;
        let e = solve(grid(2, &z, &[0., 2.]));
        assert_eq!(e.mesh.points.local.cells[0].vertices().len(), 3);
        assert!(!e.mesh.points.local.cells[0]
            .vertices()
            .contains(&(missing as u32)));
        assert_eq!(e.mesh.points.local.boundary.len(), 3);
        check_areas(&e.output, &[0.5]);
    }
}

#[test]
fn a_missing_corner_can_remove_a_collapsed_grid_cell() {
    let mut input = grid(2, &[1.; 4], &[0., 2.]);
    input.x = vec![0., 0., 1., 0.];
    input.y = vec![0., 0., 0., 1.];
    let e = solve(input);
    check_areas(&e.output, &[0.5]);
    let mut input = e.input;
    input.z[2] = NAN;
    let e = solve(input);
    assert!(e.output.fills.is_empty());
    assert!(e.mesh.points.local.cells.is_empty());
}

#[test]
fn a_masked_corner_placeholder_does_not_change_the_surviving_triangle() {
    for [x, y] in [[0., 0.], [-999., -999.], [11., 51.], [1e100, -1e100]] {
        let mut input = grid(2, &[1., 1., 1., NAN], &[0., 2.]);
        input.x = vec![10., 11., 10., x];
        input.y = vec![50., 50., 51., y];
        let e = solve(input);
        assert_eq!(e.mesh.points.local.cells.len(), 1);
        check_areas(&e.output, &[0.5]);
    }
}

#[test]
fn a_concave_cell_remnant_must_still_form_valid_adjacency() {
    for (sx, sy) in [(1., 1.), (-1., 1.), (1., -1.), (-1., -1.)] {
        let mut input = grid(3, &[1.; 6], &[0., 2.]);
        input.x = [0., 1., 2., 0., 0.2, 2.].map(|x| sx * x).to_vec();
        input.y = [0., 0., 0., 1., 0.2, 1.].map(|y| sy * y).to_vec();
        let mut e = solve(input);
        check_areas(&e.output, &[1.2]);
        e.input.z[0] = NAN;
        assert_eq!(e.compute(Layers::Both), Err(Error::InvalidAdjacency));
        assert!(!e.mesh.points.local.complete);
    }
}

#[test]
fn a_missing_sample_at_the_first_polar_ring_keeps_the_outer_triangles() {
    let mut input = grid(3, &[1.; 9], &[0., 2.]);
    input.x = vec![0., 0., 0., 1., 0., -1., 2., 0., -2.];
    input.y = vec![0., 0., 0., 0., 1., 0., 0., 2., 0.];
    let mut e = solve(input);
    check_areas(&e.output, &[4.]);
    e.input.z[4] = NAN;
    compute(&mut e, Layers::Both);
    assert_eq!(e.mesh.points.local.cells.len(), 2);
    check_areas(&e.output, &[2.]);
}

#[test]
fn reversed_grid_axes_preserve_a_varying_field_and_line_orientation() {
    for (x, y) in [
        (vec![0., 1.], vec![0., 1.]),
        (vec![1., 0.], vec![0., 1.]),
        (vec![0., 1.], vec![1., 0.]),
        (vec![1., 0.], vec![1., 0.]),
    ] {
        let mut input = grid(2, &[0.; 4], &[NEG, 0.25, INF]);
        input.z = y.iter().flat_map(|_| x.iter().copied()).collect();
        input.x = x;
        input.y = y;
        let e = solve(input);
        assert_eq!(paths(&e.output, 1), [&[[0.25, 1.], [0.25, 0.]]]);
        check_areas(&e.output, &[0.25, 0.75]);
    }
}

#[test]
fn a_grid_cell_needs_three_finite_corners() {
    for mask in 0u32..16 {
        let z: [f64; 4] = std::array::from_fn(|i| if mask & (1 << i) != 0 { INF } else { 1. });
        let e = solve(grid(2, &z, &[0., 2.]));
        let area = match mask.count_ones() {
            0 => 1.,
            1 => 0.5,
            _ => 0.,
        };
        check_areas(&e.output, &[area]);
    }
}

#[test]
fn explicit_mask_drops_only_the_named_face() {
    let mut input = square(&[1.; 4], &[0., 2.]);
    input.mask[0] = 1;
    let e = solve(input);
    assert_eq!(e.mesh.points.local.cells.len(), 1);
    assert_eq!(e.mesh.points.local.cells[0].vertices(), [0, 3, 2]);
    assert_eq!(e.mesh.points.local.boundary.len(), 3);
    check_areas(&e.output, &[0.5]);
}

#[test]
fn nonfinite_vertex_removes_all_incident_triangles() {
    for invalid in [NAN, NEG, INF] {
        let e = solve(square(&[invalid, 1., 1., 1.], &[0., 2.]));
        assert!(e.mesh.points.local.cells.is_empty());
        let e = solve(square(&[1., invalid, 1., 1.], &[0., 2.]));
        check_areas(&e.output, &[0.5]);
    }
}

#[test]
fn empty_triangulation_has_empty_output_at_every_level() {
    let e = solve(triangles(&[], &[], &[], &[0., 1., 2.]));
    assert_eq!(e.output.levels, [0, 0, 0, 0]);
    assert_eq!(e.output.bands, [0, 0, 0]);
}

#[test]
fn coincident_coordinates_on_disconnected_faces_do_not_weld() {
    // Two triangles touch at the origin, but use distinct vertex IDs.
    let e = solve(triangles(
        &[[0., 0.], [1., 0.], [0., 1.], [0., 0.], [-1., 0.], [0., -1.]],
        &[[0, 1, 2], [3, 4, 5]],
        &[0., 1., -1., 0., 1., -1.],
        &[NEG, 0., INF],
    ));
    assert_eq!(e.mesh.points.local.boundary.len(), 6);
    assert_eq!(paths(&e.output, 1).len(), 2);
    assert_eq!(e.output.bands, [0, 2, 4]);
}

#[test]
fn reversed_axes_and_warped_coordinates_keep_positive_exteriors() {
    let mut input = grid(2, &[1.; 4], &[0., 2.]);
    input.x = vec![4., 1.];
    input.y = vec![-2., 3.];
    check_areas(&solve(input).output, &[15.]);
    let mut warped = grid(2, &[1.; 4], &[0., 2.]);
    warped.x = vec![0., 2., 0.5, 3.5];
    warped.y = vec![0., 0., 2., 2.];
    check_areas(&solve(warped).output, &[5.]);
}

#[test]
fn either_grid_axis_can_be_expanded_independently() {
    let mut input = grid(3, &[1.; 6], &[0., 2.]);
    input.x = vec![0., 1., 2., 1., 2., 3.];
    check_areas(&solve(input).output, &[2.]);
    let mut input = grid(3, &[1.; 6], &[0., 2.]);
    input.y = vec![0., 1., 2., 2., 3., 4.];
    check_areas(&solve(input).output, &[4.]);
}

#[test]
fn nonfinite_coordinates_rejected_even_on_excluded_vertices() {
    for invalid in [NAN, NEG, INF] {
        let mut t = square(&[NAN; 4], &[0.]);
        t.x[1] = invalid;
        assert_eq!(Mesh::default().build(&t), Err(Error::NonFiniteCoordinate));
        let mut g = grid(2, &[0.; 4], &[0.]);
        g.y[0] = invalid;
        assert_eq!(Mesh::default().build(&g), Err(Error::NonFiniteCoordinate));
    }
}

#[test]
fn invalid_face_indices_rejected_before_applying_mask() {
    for id in [4, u32::MAX] {
        let mut t = square(&[0.; 4], &[0.]);
        t.mask[1] = 1;
        t.faces[1][0] = id;
        assert_eq!(Mesh::default().build(&t), Err(Error::InvalidVertexIndex));
    }
}

#[test]
fn zero_area_and_overflowing_cells_rejected() {
    let mut t = square(&[0.; 4], &[0.]);
    t.faces[1] = [0, 0, 2];
    assert_eq!(Mesh::default().build(&t), Err(Error::DegenerateCell));
    for width in [0., f64::MAX] {
        let mut g = grid(2, &[0.; 4], &[0.]);
        g.x = vec![0., width];
        g.y = vec![0., 2.];
        assert_eq!(Mesh::default().build(&g), Err(Error::DegenerateCell));
    }
}

#[test]
fn masked_degenerate_face_does_not_invalidate_active_mesh() {
    let mut t = square(&[1.; 4], &[0., 2.]);
    t.mask[0] = 1;
    t.faces[0] = [0, 0, 0];
    check_areas(&solve(t).output, &[0.5]);
}

#[test]
fn repeated_face_and_third_neighbor_are_rejected() {
    let mut t = square(&[0.; 4], &[0.]);
    t.faces[1] = [3, 1, 0];
    assert_eq!(Mesh::default().build(&t), Err(Error::InvalidAdjacency));
    let t = triangles(
        &[[0., 0.], [1., 0.], [0., 1.], [0., -1.], [1., 1.]],
        &[[0, 1, 2], [1, 0, 3], [0, 1, 4]],
        &[1.; 5],
        &[0.],
    );
    assert_eq!(Mesh::default().build(&t), Err(Error::InvalidAdjacency));
}

#[test]
fn folded_grid_cannot_claim_the_same_side_twice() {
    let mut input = grid(3, &[0.; 6], &[0.]);
    input.x = vec![0., 1., 0.];
    assert_eq!(Mesh::default().build(&input), Err(Error::InvalidAdjacency));
}

#[test]
fn a_failed_partial_build_is_never_reused() {
    let mut e = solve(square(&[1.; 4], &[0., 2.]));
    e.input.faces[1][0] = 4;
    e.mesh.invalidate();
    assert_eq!(e.compute(Layers::Both), Err(Error::InvalidVertexIndex));
    assert!(!e.mesh.points.local.complete);
    e.input.faces[1][0] = 0;
    compute(&mut e, Layers::Both);
    assert_eq!(e.mesh.points.local.cells.len(), 2);
    check_areas(&e.output, &[1.]);
}

// Inject damaged cached boundaries to exercise error propagation without
// needing an invalid mesh to slip through the topology builder.
#[test]
fn trace_clears_links_before_reporting_an_open_band() {
    setup(4, 2, 0, 2, 2);
    levels(2);
    ENGINE.with_borrow_mut(|s| {
        s.input.x.copy_from_slice(&[0., 1.]);
        s.input.y.copy_from_slice(&[0., 1.]);
        s.input.z.fill(0.5);
        s.input.levels.copy_from_slice(&[0., 1.]);
        s.compute(Layers::Both).unwrap();
        s.mesh.points.local.boundary.pop();
    });
    assert_eq!(run(3), -5);
    ENGINE.with_borrow_mut(|s| {
        assert!(s.trace.links_are_clear());
        s.mesh.invalidate();
        s.compute(Layers::Both).unwrap();
        check_areas(&s.output, &[1.]);
    });
}

#[test]
fn a_reversed_domain_boundary_reports_an_orphan_hole() {
    let mut e = solve(grid(2, &[0.5; 4], &[0., 1.]));
    for (a, b, _) in &mut e.mesh.points.local.boundary {
        std::mem::swap(a, b)
    }
    assert_eq!(e.compute(Layers::Both), Err(Error::OrphanHole));
}
