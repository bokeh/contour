use super::*;
use crate::tests::{near, vertices};

#[test]
fn a_hole_needs_an_enclosing_exterior() {
    let p = vertices([[0., 0.], [1., 1.], [1., 0.], [5., 5.], [6., 5.], [5., 6.]]);
    for r in [
        vec![vec![0, 1, 2, 0]],
        vec![vec![0, 1, 2, 0], vec![3, 4, 5, 3]],
    ] {
        assert!(matches!(polygons(&p, r), Err(Error::OrphanHole)));
    }
}

#[test]
fn one_contact_does_not_attach_an_exterior_hole() {
    let p = vertices([[0., 0.], [1., 0.], [0., 1.], [-1., 0.], [0., -1.]]);
    let rings = vec![vec![0, 1, 2, 0], vec![3, 0, 4, 3]];
    assert!(matches!(polygons(&p, rings), Err(Error::OrphanHole)));
}

#[test]
fn only_numerically_unresolved_orphans_are_discarded() {
    let u = f64::EPSILON;
    let mut p = vertices([
        [0., 0.],
        [2., 0.],
        [2., 2.],
        [0., 2.],
        [1., 1.],
        [1. + u, 1. + u],
        [1. + 2. * u, 1. + u],
    ]);
    let hole = vec![4, 5, 6, 4];
    // A well-resolved input ring still requires a parent.
    assert!(matches!(
        polygons(&p, vec![hole.clone()]),
        Err(Error::OrphanHole)
    ));
    // A mixed ring can be below rounding precision. A larger one cannot.
    p.crossings = p.local.vertices.split_off(5);
    assert!(polygons(&p, vec![hole.clone()]).unwrap().is_empty());
    assert!(matches!(
        polygons(&p, vec![vec![0, 5, 1, 0]]),
        Err(Error::OrphanHole)
    ));
    // Preserve the same tiny ring as a hole inside a shell or as an island.
    let result = polygons(&p, vec![vec![0, 1, 2, 3, 0], hole.clone()]).unwrap();
    assert_eq!(result[0].rings[1], hole);
    let result = polygons(&p, vec![vec![4, 6, 5, 4]]).unwrap();
    assert_eq!(result[0].area, u * u);
}

#[test]
fn hole_in_a_nested_island_belongs_to_the_smallest_container() {
    let mut p = Points::default();
    let mut boxes = vec![];
    for inset in 0..4 {
        let lo = inset as f64;
        let hi = 10. - lo;
        p.local
            .vertices
            .extend([[lo, lo], [hi, lo], [hi, hi], [lo, hi]]);
        let mut r = vec![0, 1, 2, 3, 0];
        for k in &mut r {
            *k += 4 * inset
        }
        if inset % 2 == 1 {
            r.reverse()
        }
        boxes.push(r);
    }
    let [a, b, c, d]: [Path; 4] = boxes.try_into().unwrap();
    let shells = polygons(&p, vec![d.clone(), a.clone(), b.clone(), c.clone()]).unwrap();
    assert_eq!(shells.len(), 2);
    assert_eq!(shells[0].rings, [c, d]);
    assert_eq!(shells[1].rings, [a, b]);
}

#[test]
fn concave_shell_rejects_hole_in_its_bounding_box_notch() {
    let mut p = vertices([
        [0., 0.],
        [4., 0.],
        [4., 1.],
        [1., 1.],
        [1., 4.],
        [0., 4.],
        [2., 2.],
        [2., 3.],
        [3., 2.],
    ]);
    let shell = vec![0, 1, 2, 3, 4, 5, 0];
    let shells = polygons(&p, vec![shell.clone()]).unwrap();
    assert!(shells[0].contains(&p, 0.5, 1.));
    assert!(!shells[0].contains(&p, 2.5, 2.5));
    assert!(!shells[0].contains(&p, 0.5, -1.));
    assert!(!shells[0].contains(&p, 0.5, 5.));
    assert!(!shells[0].contains(&p, 10., 0.5));
    assert!(matches!(
        polygons(&p, vec![shell, vec![6, 7, 8, 6]]),
        Err(Error::OrphanHole)
    ));

    // Compare the batch search to individual rays, including the shared
    // height of both notch vertices and rays entirely outside the box.
    let mut holes = vec![];
    let mut expected = vec![];
    for row in -1..=9 {
        for col in -1..=8 {
            let x = f64::from(col) * 0.5 + 0.25;
            let y = f64::from(row) * 0.5;
            holes.push(hole_with_probe(&mut p, x, y));
            expected.push(shells[0].contains(&p, x, y).then_some(0));
        }
    }
    assert_eq!(indexed_parents(&p, &shells, &holes), expected);
}

#[test]
fn distant_small_shell_retains_its_winding() {
    let x = 1e12;
    let p = vertices([[x, x], [x + 0.25, x], [x + 0.25, x + 0.5], [x, x + 0.5]]);
    let shells = polygons(&p, vec![vec![0, 1, 2, 3, 0]]).unwrap();
    near(shells[0].area, 0.25); // Twice the area.
}

#[test]
fn collinear_ring_is_discarded() {
    let p = vertices([[0., 0.], [1., 0.], [2., 0.]]);
    assert!(polygons(&p, vec![vec![0, 1, 2, 0]]).unwrap().is_empty());
}

#[test]
fn tiny_collinear_ring_is_distinct_from_area_underflow() {
    // Both rings span the same box, whose area rounds to zero.
    let side = 2_f64.powi(-540);
    let mid = side / 2.;
    let p = vertices([[0., 0.], [mid, mid], [side, side], [0., side]]);
    assert!(polygons(&p, vec![vec![0, 1, 2, 0]]).unwrap().is_empty());
    assert!(matches!(
        polygons(&p, vec![vec![0, 2, 3, 0]]),
        Err(Error::DegenerateCell)
    ));
}

fn square(points: &mut Points, x: f64, y: f64, size: f64) -> Path {
    let i = points.len() as u32;
    points
        .local
        .vertices
        .extend([[x, y], [x + size, y], [x + size, y + size], [x, y + size]]);
    vec![i, i + 1, i + 2, i + 3, i]
}

fn hole_with_probe(points: &mut Points, x: f64, y: f64) -> (Path, f64) {
    let mut hole = square(points, x, y - 0.125, 0.25);
    hole.reverse();
    (hole, -0.125)
}

#[test]
fn later_shells_skip_assigned_holes_at_the_same_height() {
    let mut points = Points::default();
    let mut rings = vec![];
    for i in 0..=32 {
        rings.push(square(&mut points, 128. * i as f64, 0., 64. + i as f64));
    }
    // The smallest shell claims the first batch. Leave one hole for the
    // largest shell so a simple exit when all holes are assigned cannot help.
    for i in 0..24 {
        let mut hole = square(&mut points, 1. + 2. * i as f64, 1., 1.);
        hole.reverse();
        rings.push(hole);
    }
    let mut last = square(&mut points, 128. * 32. + 1., 1., 1.);
    last.reverse();
    rings.push(last.clone());

    PROBE_VISITS.set(0);
    let shells = polygons(&points, rings).unwrap();
    assert_eq!(shells[0].rings.len(), 25);
    assert_eq!(shells[32].rings[1], last);
    assert_eq!(PROBE_VISITS.get(), 24 + shells.len());
}

#[test]
fn interleaved_probes_match_a_direct_parent_search() {
    let mut points = Points::default();
    let rings = (0..6)
        .map(|i| square(&mut points, 64. * i as f64, 3. * i as f64, 48. + i as f64))
        .collect();
    let shells = polygons(&points, rings).unwrap();
    let mut holes = vec![];
    let mut expected = vec![];
    // Interleave heights from different shells, including points in the
    // gaps, so later searches start inside runs of previously assigned probes.
    for i in 0..256 {
        let x = (97 * i % 384) as f64 + 0.25;
        let y = (41 * i % 72) as f64 + 0.25;
        holes.push(hole_with_probe(&mut points, x, y));
        expected.push(shells.iter().position(|s| s.contains(&points, x, y)));
    }
    assert_eq!(indexed_parents(&points, &shells, &holes), expected);
}

#[test]
fn many_holes_preserve_parent_and_encounter_order() {
    let mut p = Points::default();
    let outer = square(&mut p, 0., 0., 100.);
    let mut lake = square(&mut p, 5., 5., 90.);
    lake.reverse();
    let island = square(&mut p, 10., 10., 80.);
    let mut rings = vec![outer.clone(), lake.clone(), island.clone()];
    let mut expected = vec![island];
    // The first midpoint rounds onto the island's top edge. The outer
    // shell would also contain that point, but must not inherit the hole.
    let i = p.len() as u32;
    p.local
        .vertices
        .extend([[10., 90.], [12., 90_f64.next_down()], [11., 88.]]);
    let touching = vec![i, i + 1, i + 2, i];
    rings.push(touching.clone());
    expected.push(touching);
    for i in 0..256 {
        let mut hole = square(
            &mut p,
            12. + 4. * (i % 16) as f64,
            12. + 4. * (i * 7 % 17) as f64,
            1.,
        );
        hole.reverse();
        rings.push(hole.clone());
        expected.push(hole);
    }
    let shells = polygons(&p, rings.clone()).unwrap();
    assert_eq!(shells[0].rings, expected);
    assert_eq!(shells[1].rings, [outer, lake]);

    let mut orphan = square(&mut p, 110., 40., 1.);
    orphan.reverse();
    rings.push(orphan);
    assert!(matches!(polygons(&p, rings), Err(Error::OrphanHole)));
}

#[test]
fn disjoint_shells_match_their_own_holes_even_at_identical_heights() {
    let mut p = Points::default();
    let mut rings = vec![];
    for i in 0..256 {
        let x = 1e12 + 8. * (i % 16) as f64;
        let y = 8. * (i / 16) as f64;
        rings.push(square(&mut p, x, y, 6.));
        let mut hole = square(&mut p, x + 1., y + 1., 2.);
        hole.reverse();
        rings.push(hole);
    }
    let shells = polygons(&p, rings).unwrap();
    assert_eq!(shells.len(), 256);
    for shell in shells {
        assert_eq!(shell.rings.len(), 2);
        assert_eq!(shell.rings[1][0], shell.rings[0][0] + 4);
    }
}
