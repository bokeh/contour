use super::*;
use crate::polygon::polygons;
use crate::tests::vertices;

#[test]
fn shuffled_edges_form_maximal_open_strokes_before_loops() {
    let edges = [(4, 5), (1, 2), (5, 6), (0, 1), (6, 4), (2, 3)];
    let mut t = Trace::default();
    assert_eq!(t.lines(7, &edges), [vec![0, 1, 2, 3], vec![4, 5, 6, 4]]);
    assert!(t.links_are_clear());
}

#[test]
fn encounter_order_does_not_depend_on_stroke_direction() {
    let edges = [(1, 2), (3, 4), (0, 1), (4, 5)];
    assert_eq!(
        Trace::default().lines(6, &edges),
        [vec![0, 1, 2], vec![3, 4, 5]]
    );
}

#[test]
fn branch_vertices_terminate_each_arm() {
    let mut paths = Trace::default().lines(6, &[(1, 0), (0, 2), (0, 3), (4, 0), (5, 4)]);
    paths.sort();
    assert_eq!(paths, [vec![0, 2], vec![0, 3], vec![1, 0], vec![5, 4, 0]]);
}

#[test]
fn a_second_incoming_edge_also_requires_the_graph() {
    let mut trace = Trace::default();
    let paths = trace.lines(3, &[(0, 1), (2, 1)]);
    assert_eq!(paths, [vec![0, 1, 2]]);
    assert!(trace.links_are_clear());
}

#[test]
fn reverse_traversal_preserves_the_preferred_stroke_direction() {
    assert_eq!(
        branched_lines(&[(3, 2), (2, 1), (1, 0)]),
        [vec![3, 2, 1, 0]]
    );
    assert_eq!(
        branched_lines(&[(2, 1), (2, 1), (1, 0), (0, 1)]),
        [vec![2, 1, 0]]
    );
}

#[test]
fn two_cycles_sharing_a_vertex_stay_separate() {
    let points = vertices([[0., 0.], [1., 0.], [0., 1.], [-1., 0.], [0., -1.]]);
    let edges = [(0, 1), (1, 2), (2, 0), (0, 3), (3, 4), (4, 0)];
    let rings = Trace::default().rings(&points, &edges).unwrap();
    assert_eq!(rings, [vec![0, 1, 2, 0], vec![0, 3, 4, 0]]);
    assert_eq!(polygons(&points, rings).unwrap().len(), 2);
}

#[test]
fn touching_hole_closes_a_suffix_before_returning_to_start() {
    // The upper edge of the outer square touches the top of the inner
    // diamond. A stroke arriving at 3 has a choice between two successors.
    let p = vertices([
        [0., 0.],
        [4., 0.],
        [4., 4.],
        [2., 4.],
        [0., 4.],
        [3., 3.],
        [2., 2.],
        [1., 3.],
    ]);
    let edges = [
        (0, 1),
        (1, 2),
        (2, 3),
        (3, 4),
        (4, 0),
        (3, 5),
        (5, 6),
        (6, 7),
        (7, 3),
    ];
    let r = branched_rings(&p, &edges).unwrap();
    assert_eq!(r, [vec![3, 5, 6, 7, 3], vec![0, 1, 2, 3, 4, 0]]);
    let shells = polygons(&p, r).unwrap();
    assert_eq!(shells.len(), 1);
    assert_eq!(shells[0].rings.len(), 2);
}

#[test]
fn a_shared_interior_edge_dissolves_from_the_exterior() {
    let pts = vertices([[0., 0.], [1., 0.], [1., 1.], [0., 1.]]);
    let r = branched_rings(&pts, &[(0, 1), (1, 2), (2, 0), (0, 2), (2, 3), (3, 0)]).unwrap();
    assert_eq!(r, [vec![0, 1, 2, 3, 0]]);
}

#[test]
fn repeated_directed_edges_cancel_one_opposite_occurrence_at_a_time() {
    let points = vertices([[0., 0.], [1., 0.], [0., 1.]]);
    let edges = [(0, 1), (0, 1), (1, 0), (1, 2), (2, 0)];
    for reversed in [false, true] {
        let mut edges = edges;
        if reversed {
            edges.reverse();
        }
        for rotate in 0..edges.len() {
            let mut edges = edges;
            edges.rotate_left(rotate);
            assert_eq!(branched_rings(&points, &edges).unwrap(), [vec![0, 1, 2, 0]]);
        }
    }
}

#[test]
fn repeated_closed_boundaries_preserve_their_multiplicity() {
    let points = vertices([[0., 0.], [1., 0.], [0., 1.]]);
    let edges = [(0, 1), (1, 2), (2, 0), (0, 1), (1, 2), (2, 0)];
    assert_eq!(
        branched_rings(&points, &edges).unwrap(),
        [vec![0, 1, 2, 0], vec![0, 1, 2, 0]]
    );
}

#[test]
fn open_filled_boundaries_fail_in_both_tracers() {
    let pts = vertices([[0., 0.]; 4]);
    assert_eq!(
        Trace::default().rings(&pts, &[(0, 1), (1, 2)]),
        Err(Error::OpenRing)
    );
    assert_eq!(
        branched_rings(&pts, &[(0, 1), (0, 2)]),
        Err(Error::OpenRing)
    );
    assert_eq!(
        branched_rings(&pts, &[(0, 1), (1, 2), (2, 1)]),
        Err(Error::OpenRing)
    );
    // Enter a cycle at a vertex that already has one extra incoming edge.
    assert_eq!(
        branched_rings(&pts, &[(0, 1), (1, 2), (2, 3), (3, 1)]),
        Err(Error::OpenRing)
    );
}

#[test]
fn open_chain_from_the_middle_cannot_hide_among_valid_rings() {
    let points = vertices([[0., 0.]; 6]);
    let mut t = Trace::default();
    let mixed = [(1, 2), (0, 1), (3, 4), (4, 5), (5, 3)];
    assert_eq!(t.rings(&points, &mixed), Err(Error::OpenRing));
    assert!(t.links_are_clear());
    assert_eq!(t.rings(&points, &mixed[2..]).unwrap(), [vec![3, 4, 5, 3]]);
    assert_eq!(t.lines(6, &mixed), [vec![0, 1, 2], vec![3, 4, 5, 3]]);
}

#[test]
fn branched_paths_leave_no_links_on_a_smaller_mesh() {
    let mut t = Trace::default();
    let edges = [(0, 1), (1, 2), (1, 5), (3, 1)];
    assert_eq!(t.lines(6, &edges).len(), 4);
    assert_eq!(t.lines(3, &[(2, 1), (1, 0)]), [vec![2, 1, 0]]);
    assert!(t.links_are_clear());
}
