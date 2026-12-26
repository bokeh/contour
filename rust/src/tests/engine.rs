use super::*;
use crate::wasm::{levels, run, setup, ENGINE};

#[test]
fn malformed_levels_are_rejected_before_mesh_construction() {
    for levels in [
        &[][..],
        &[1., 1.],
        &[2., 1.],
        &[NAN],
        &[0., NAN],
        &[NEG, NEG],
        &[INF, INF],
    ] {
        let mut e = Engine {
            input: grid(2, &[0.; 4], levels),
            ..Engine::default()
        };
        assert_eq!(e.compute(Layers::Both), Err(Error::InvalidLevels));
        assert!(!e.mesh.points.local.complete);
    }
}

#[test]
fn one_threshold_requires_lines() {
    let mut e = Engine {
        input: grid(2, &[0.; 4], &[1.]),
        ..Engine::default()
    };
    assert_eq!(e.compute(Layers::Fills), Err(Error::InvalidLevels));
    compute(&mut e, Layers::Both);
    assert_eq!(e.output.bands, [0]);
}

#[test]
fn switching_layers_does_not_leak_previous_output() {
    let mut e = solve(square(&[0., 2., 0., 2.], &[-1., 1., 3.]));
    let all = std::mem::take(&mut e.output);
    compute(&mut e, Layers::Lines);
    assert_eq!(e.output.lines, all.lines);
    assert!(e.output.fills.is_empty());
    compute(&mut e, Layers::Fills);
    assert_eq!(e.output.fills, all.fills);
    assert!(e.output.lines.is_empty());
    compute(&mut e, Layers::Both);
    same_output(&e.output, &all);
}

#[test]
fn repeated_offsets_preserve_empty_level_and_band_rows() {
    let e = solve(grid(2, &[0., 1., 0., 1.], &[-2., -1., 0.5, 2., 3.]));
    assert_eq!(e.output.paths, [0, 2]);
    assert_eq!(e.output.levels, [0, 0, 0, 1, 1, 1]);
    assert_eq!(e.output.bands, [0, 0, 1, 2, 2]);
    assert_eq!(e.output.polygons, [0, 1, 2]);
    assert_eq!(e.output.rings, [0, 5, 10]);
}

fn check_batched_contours(mut engine: Engine, z: &[f64]) {
    // Compare rings grouped by polygon so a misplaced hole cannot pass.
    fn polygons(o: &Output, band: usize) -> Vec<Vec<&[Point]>> {
        span(&o.bands, band)
            .map(|p| span(&o.polygons, p).map(|r| ring(o, r)).collect())
            .collect()
    }

    let cuts = [NEG, -2., -0.5, 0., 1., 2.5, 4., INF];
    let batch = engine.contours(z, &cuts, Layers::Both).unwrap().clone();
    validate(&batch, cuts.len(), Layers::Both);
    for (i, &level) in cuts.iter().enumerate() {
        let one = engine.contours(z, &[level], Layers::Lines).unwrap();
        validate(one, 1, Layers::Lines);
        assert_eq!(paths(&batch, i), paths(one, 0), "level {level}");
    }
    for (i, pair) in cuts.windows(2).enumerate() {
        let one = engine.contours(z, pair, Layers::Fills).unwrap();
        validate(one, 2, Layers::Fills);
        assert_eq!(polygons(&batch, i), polygons(one, 0), "band {pair:?}");
    }
}

#[test]
fn batched_grid_matches_individual_levels_and_bands() {
    let axis = vec![0., 1., 1.5, 3., 5.];
    let grid = Engine::grid(5, 5, axis.clone(), axis).unwrap();
    let mut z = [1.; 25];
    z[0] = -1.;
    z[1] = 3.;
    z[5] = 3.;
    z[12] = NAN;
    z[24] = -1.;
    check_batched_contours(grid, &z);
}

#[test]
fn batched_triangles_match_individual_levels_and_bands() {
    let mesh = Engine::triangulation(
        vec![0., 3., 3., 0., 1.],
        vec![0., 0., 2., 2., 0.75],
        vec![[0, 1, 4], [1, 2, 4], [2, 3, 4], [3, 0, 4]],
        None,
    )
    .unwrap();
    check_batched_contours(mesh, &[-1., 0., -1., 0., 3.]);
}

#[test]
fn changing_level_count_and_values_matches_a_fresh_mesh() {
    let z = [0., 2., 1., 3.];
    let mut e = solve(square(&z, &[0.5]));
    for n in [257, 3, 1, 67, 2, 9] {
        let levels: Vec<_> = (0..n).map(|i| 3. * (i as f64 + 0.5) / n as f64).collect();
        e.input.levels = levels.clone();
        compute(&mut e, Layers::Both);
        same_output(&e.output, &solve(square(&z, &levels)).output);
    }
}

#[test]
fn mask_changes_in_place_invalidate_cached_grid_topology() {
    let levels = [NEG, 0.25, 1.25, INF];
    let mut z = [0., 1., 2., 0., 1., 2., 0., 1., 2.];
    let mut e = solve(grid(3, &z, &levels));
    for center in [NAN, 2., -1., NEG, INF, 1.] {
        z[4] = center;
        e.input.z[4] = center;
        compute(&mut e, Layers::Both);
        same_output(&e.output, &solve(grid(3, &z, &levels)).output);
    }
}

#[test]
fn changing_triangle_samples_invalidates_intersections_and_active_faces() {
    let levels = [NEG, 0., 0.5, INF];
    let mut e = solve(square(&[0.; 4], &levels));
    for z in [
        [1., 0., 1., 0.],
        [NAN, 0., 1., 0.],
        [-1., 1., 1., -1.],
        [1., INF, 1., 1.],
        [0.; 4],
    ] {
        e.input.z.copy_from_slice(&z);
        compute(&mut e, Layers::Both);
        same_output(&e.output, &solve(square(&z, &levels)).output);
    }
}

#[test]
fn independent_engines_never_share_mesh_or_scratch_space() {
    let mut a = solve(grid(2, &[0., 2., 2., 0.], &[NEG, 1., INF]));
    let mut b = solve(square(&[2., 0., 0., 2.], &[NEG, 1., INF]));
    for _ in 0..4 {
        compute(&mut a, Layers::Both);
        compute(&mut b, Layers::Both);
        check_areas(&a.output, &[0.75, 0.25]);
        check_areas(&b.output, &[0.25, 0.75]);
        assert_ne!(a.output.lines, b.output.lines);
    }
}

#[test]
fn setup_rejects_invalid_dimensions() {
    // Native tests never dereference the ABI's truncated 32-bit pointers.
    for (n, nx, lx, ly) in [
        (4, 0, 3, 4),
        (4, 0, 4, 3),
        (4, 1, 1, 4),
        (5, 2, 2, 2),
        (2, 2, 2, 1),
        (4, 2, 3, 2),
        (4, 2, 2, 3),
    ] {
        assert_eq!(setup(n, nx, 0, lx, ly), -8);
    }
}

#[test]
fn exported_entry_points_can_recover_after_errors_and_clear_masks() {
    setup(3, 0, 1, 3, 3);
    levels(2);
    ENGINE.with_borrow_mut(|s| {
        s.input.x.copy_from_slice(&[0., 1., 0.]);
        s.input.y.copy_from_slice(&[0., 0., 1.]);
        s.input.faces[0] = [0, 1, 2];
        s.input.mask[0] = 1;
        s.input.levels.copy_from_slice(&[0., 1.]);
        s.input.z.fill(1.);
    });
    run(3);
    ENGINE.with_borrow(|s| check_areas(&s.output, &[0.]));
    setup(3, 0, 1, 3, 3);
    for invalid in [0, 4, 5, u32::MAX] {
        assert_eq!(run(invalid), -7);
    }
    run(3);
    ENGINE.with_borrow(|s| {
        assert_eq!(s.input.mask, [0]);
        check_areas(&s.output, &[0.5]);
        assert_eq!(s.descriptor[7], 4);
    });
}

#[test]
fn host_buffers_keep_their_addresses_on_failure_and_retry() {
    setup(4, 2, 0, 2, 2);
    levels(2);
    let addresses = |s: &Engine| (s.input.z.as_ptr(), s.input.levels.as_ptr());
    let original = ENGINE.with_borrow_mut(|s| {
        s.input.x.copy_from_slice(&[0., 1.]);
        s.input.y.copy_from_slice(&[0., 1.]);
        s.input.z.copy_from_slice(&[0., 1., 0., 1.]);
        s.input.levels.fill(0.25);
        addresses(s)
    });
    assert_eq!(run(3), Error::InvalidLevels.code());
    ENGINE.with_borrow_mut(|s| {
        assert_eq!(addresses(s), original);
        s.input.levels[1] = 0.75;
    });
    let descriptor = run(3);
    ENGINE.with_borrow(|s| {
        assert_eq!(descriptor, s.descriptor.as_ptr() as i32);
        assert_eq!(addresses(s), original);
        check_areas(&s.output, &[0.5]);
    });
}

#[test]
fn version_and_allocation_guards() {
    assert_eq!(crate::wasm::abi_version(), 1);
    assert_eq!(levels(usize::MAX), -8);
    assert_eq!(setup(usize::MAX, 0, 0, usize::MAX, usize::MAX), -8);
    assert_eq!(setup(3, 0, usize::MAX, 3, 3), -8);
    assert_eq!(setup(4, 2, 1, 2, 2), -8);
}

#[test]
fn native_api_rejects_invalid_shapes_and_recovers_after_bad_requests() {
    assert!(Engine::grid(usize::MAX, 2, vec![], vec![]).is_err());
    assert!(Engine::grid(0, 0, vec![], vec![]).is_err());
    assert!(Engine::grid(2, 2, vec![0.], vec![0., 1.]).is_err());
    assert!(Engine::triangulation(vec![0.], vec![], vec![], None).is_err());
    assert!(Engine::triangulation(vec![], vec![], vec![], Some(vec![1])).is_err());
    let mut g = Engine::grid(2, 2, vec![0., 1.], vec![0., 1.]).unwrap();
    assert!(matches!(
        g.contours(&[0.], &[0.], Layers::Both),
        Err(Error::InvalidShape)
    ));
    assert!(matches!(
        g.contours(&[0.; 4], &[], Layers::Both),
        Err(Error::InvalidLevels)
    ));
    let out = g.contours(&[0., 1., 0., 1.], &[0.5], Layers::Both).unwrap();
    assert_eq!(out.lines, [[0.5, 1.], [0.5, 0.]]);
}

#[test]
fn masked_native_mesh_and_grid_agree_on_an_affine_plateau() {
    let mut grid = Engine::grid(2, 2, vec![0., 1.], vec![0., 1.]).unwrap();
    let mut tri = Engine::triangulation(
        vec![0., 1., 1., 0.],
        vec![0., 0., 1., 1.],
        vec![[0, 1, 2], [0, 2, 3], [3, 3, 3]],
        Some(vec![0, 0, 1]),
    )
    .unwrap();
    for z in [[1.; 4], [0., 1., 1., 0.], [1., 2., 2., 1.]] {
        let levels = [NEG, 0.5, 1., 1.5, INF];
        let a = grid
            .contours(&[z[0], z[1], z[3], z[2]], &levels, Layers::Both)
            .unwrap();
        let b = tri.contours(&z, &levels, Layers::Both).unwrap();
        assert_eq!(areas(a), areas(b));
        assert_eq!(a.levels, b.levels);
    }
}

#[test]
fn default_mask_retains_each_triangle_across_updates() {
    let mut mesh =
        Engine::triangulation(vec![0., 2., 0.], vec![0., 0., 1.], vec![[0, 1, 2]], None).unwrap();
    for (z, expected) in [([1.; 3], 1.), ([1., NAN, 1.], 0.), ([1.; 3], 1.)] {
        let out = mesh.contours(&z, &[0., 2.], Layers::Both).unwrap();
        check_areas(out, &[expected]);
    }
}

#[test]
fn native_errors_preserve_the_binary_codes() {
    let errors = [
        Error::NonFiniteCoordinate,
        Error::InvalidVertexIndex,
        Error::DegenerateCell,
        Error::InvalidAdjacency,
        Error::OpenRing,
        Error::OrphanHole,
        Error::InvalidLevels,
        Error::InvalidShape,
        Error::VertexLimit,
        Error::EdgeLimit,
        Error::LevelLimit,
    ];
    for (i, error) in errors.into_iter().enumerate() {
        assert_eq!(error.code(), -(i as i32 + 1));
        assert!(!error.to_string().is_empty());
    }
}

#[test]
fn native_errors_propagate_into_standard_errors() {
    fn caller() -> std::result::Result<(), Box<dyn std::error::Error + Send + Sync>> {
        Engine::grid(0, 0, vec![], vec![])?;
        Ok(())
    }
    let error = caller().unwrap_err();
    assert_eq!(error.downcast_ref::<Error>(), Some(&Error::InvalidShape));
}

#[test]
fn debug_formats_mesh_and_result_sizes_without_dumping_buffers() {
    let mut grid = Engine::grid(3, 2, vec![0., 1., 2.], vec![0., 1.]).unwrap();
    let summary = format!("{grid:?}");
    assert!(summary.contains("columns: 3, rows: 2, vertices: 6"));
    assert_eq!(format!("{:?}", grid.fork()), summary);
    assert_eq!(format!("{grid:?}"), summary);
    assert!(format!("{:?}", Output::default()).contains("paths: 0"));

    let mesh = solve(square(&[0., 1., 0., 1.], &[0.25, 0.75]));
    assert!(format!("{mesh:?}").contains("triangles: 2, vertices: 4"));
    let summary = format!("{:?}", mesh.output);
    assert!(summary.contains("levels: 2, paths: 2, line_points: 6"));
    assert!(summary.contains("bands: 1, polygons: 1, rings: 1, fill_points: 7"));
    assert!(!summary.contains('['));

    // Both success types must support Debug for consumers testing failure cases.
    assert_eq!(
        Engine::grid(0, 0, vec![], vec![]).unwrap_err(),
        Error::InvalidShape
    );
    assert_eq!(
        grid.contours(&[0.; 6], &[], Layers::Lines).unwrap_err(),
        Error::InvalidLevels
    );
}

#[test]
fn cloned_output_survives_the_next_extraction() {
    let mut grid = Engine::grid(2, 2, vec![0., 1.], vec![0., 1.]).unwrap();
    let saved: Output = grid
        .contours(&[0., 1., 0., 1.], &[0.25, 0.75], Layers::Both)
        .unwrap()
        .clone();
    let same = saved.clone();
    grid.contours(&[0., 0., 1., 1.], &[0.5], Layers::Lines)
        .unwrap();
    assert_eq!(saved, same);
    assert_eq!(
        saved.lines,
        [[0.25, 1.], [0.25, 0.], [0.75, 1.], [0.75, 0.]]
    );
    assert!(!saved.fills.is_empty());
}
