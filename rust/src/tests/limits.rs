use super::*;

const FIELD: [f64; 4] = [0., 1., 0., 1.];
const LEVELS: [f64; 2] = [0.25, 0.75];

fn unit_grid() -> Engine {
    Engine::grid(2, 2, vec![0., 1.], vec![0., 1.]).unwrap()
}

#[test]
fn output_limit_is_shared_by_both_layers_and_resets_on_retry() {
    let mut grid = unit_grid();
    let mut limits = Limits {
        max_vertices: 8,
        max_edges: 4,
        max_levels: 2,
    };
    grid.set_limits(limits);
    // Two two-point lines and a quadrilateral with its closing point.
    assert_eq!(
        grid.contours(&FIELD, &LEVELS, Layers::Lines)
            .unwrap()
            .lines
            .len(),
        4
    );
    assert_eq!(
        grid.contours(&FIELD, &LEVELS, Layers::Fills)
            .unwrap()
            .fills
            .len(),
        5
    );
    assert!(matches!(
        grid.contours(&FIELD, &LEVELS, Layers::Both),
        Err(Error::VertexLimit)
    ));
    assert!(grid.output.fills.is_empty());
    assert!(grid.trace.links_are_clear());

    limits.max_vertices = 9;
    grid.set_limits(limits);
    let expected = solve(super::grid(2, &FIELD, &LEVELS));
    for _ in 0..2 {
        same_output(
            grid.contours(&FIELD, &LEVELS, Layers::Both).unwrap(),
            &expected.output,
        );
    }
}

#[test]
fn zero_is_a_limit_and_empty_layers_cost_nothing() {
    let mut grid = unit_grid();
    grid.set_limits(Limits {
        max_vertices: 0,
        max_edges: 0,
        max_levels: 1,
    });
    assert!(grid
        .contours(&FIELD, &[2.], Layers::Lines)
        .unwrap()
        .lines
        .is_empty());
    assert!(matches!(
        grid.contours(&FIELD, &[0.5], Layers::Lines),
        Err(Error::EdgeLimit)
    ));
    grid.set_limits(Limits {
        max_vertices: 0,
        ..Limits::default()
    });
    assert!(matches!(
        grid.contours(&FIELD, &[0.5], Layers::Lines),
        Err(Error::VertexLimit)
    ));
    assert!(grid.output.lines.is_empty());
}

#[test]
fn over_budget_cell_stops_before_caching_intersections() {
    let mut grid = unit_grid();
    let levels: Vec<_> = (1..=4096).map(|n| f64::from(n) / 8192.).collect();
    grid.set_limits(Limits {
        max_edges: levels.len() - 1,
        ..Limits::default()
    });
    assert!(matches!(
        grid.contours(&FIELD, &levels, Layers::Lines),
        Err(Error::EdgeLimit)
    ));
    assert_eq!(grid.mesh.points.len(), 4);
    assert!(grid.cuts.iter().all(Vec::is_empty));
    grid.set_limits(Limits::default());
    assert_eq!(
        grid.contours(&FIELD, &levels, Layers::Lines)
            .unwrap()
            .lines
            .len(),
        8192
    );
}

#[test]
fn charge_both_saddle_segments_and_exact_contacts() {
    let mut grid = unit_grid();
    grid.set_limits(Limits {
        max_edges: 1,
        ..Limits::default()
    });
    let saddle = [0., 1., 1., 0.];
    assert!(matches!(
        grid.contours(&saddle, &[0.5], Layers::Lines),
        Err(Error::EdgeLimit)
    ));
    grid.set_limits(Limits {
        max_edges: 2,
        ..Limits::default()
    });
    assert_eq!(
        grid.contours(&saddle, &[0.5], Layers::Lines)
            .unwrap()
            .lines
            .len(),
        4
    );

    let mut mesh = Engine {
        input: square(&[0., 1., 1., 1.], &[0.]),
        ..Engine::default()
    };
    mesh.set_limits(Limits {
        max_edges: 1,
        ..Limits::default()
    });
    assert_eq!(mesh.compute(Layers::Lines), Err(Error::EdgeLimit));
    mesh.set_limits(Limits {
        max_edges: 2,
        ..Limits::default()
    });
    compute(&mut mesh, Layers::Lines);
    assert!(mesh.output.lines.is_empty());
}

#[test]
fn adjacent_bands_share_cuts_and_charge_their_own_boundaries() {
    let mut grid = unit_grid();
    let levels = [0.25, 0.5, 0.75];
    // Three cuts shared by the layers, plus two boundary pieces per band.
    let mut limits = Limits {
        max_edges: 6,
        ..Limits::default()
    };
    grid.set_limits(limits);
    assert!(matches!(
        grid.contours(&FIELD, &levels, Layers::Both),
        Err(Error::EdgeLimit)
    ));
    limits.max_edges = 7;
    grid.set_limits(limits);
    let output = grid.contours(&FIELD, &levels, Layers::Both).unwrap();
    assert_eq!(output.levels, [0, 1, 2, 3]);
    assert_eq!(output.bands, [0, 1, 2]);
}

#[test]
fn clipped_boundary_edges_count_even_without_isolines() {
    let mut mesh =
        Engine::triangulation(vec![0., 1., 0.], vec![0., 0., 1.], vec![[0, 1, 2]], None).unwrap();
    mesh.set_limits(Limits {
        max_edges: 2,
        ..Limits::default()
    });
    assert!(matches!(
        mesh.contours(&[0.5; 3], &LEVELS, Layers::Fills),
        Err(Error::EdgeLimit)
    ));
    assert_eq!(mesh.outline.len(), 2);
    mesh.set_limits(Limits {
        max_edges: 3,
        ..Limits::default()
    });
    assert_eq!(
        mesh.contours(&[0.5; 3], &LEVELS, Layers::Fills)
            .unwrap()
            .fills
            .len(),
        4
    );
}

#[test]
fn check_levels_before_allocation_and_again_if_the_host_lowers_limits() {
    let mut grid = unit_grid();
    let too_many = vec![0.; Limits::default().max_levels + 1];
    assert!(matches!(
        grid.contours(&FIELD, &too_many, Layers::Lines),
        Err(Error::LevelLimit)
    ));
    assert_eq!(grid.input.levels.capacity(), 0);
    assert_eq!(grid.cuts.capacity(), 0);

    use crate::wasm::{levels, run, set_limits};
    set_limits(10, 10, 2);
    levels(2);
    set_limits(10, 10, 1);
    assert_eq!(levels(2), -11);
    assert_eq!(run(1), -11);
    let defaults = Limits::default();
    set_limits(
        defaults.max_vertices,
        defaults.max_edges,
        defaults.max_levels,
    );
}
