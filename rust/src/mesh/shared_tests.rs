use super::*;
use crate::{Engine, Layers};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Barrier;
use std::thread;

fn make_grid() -> Engine {
    Engine::grid(3, 2, vec![0., 1., 2.], vec![0., 1.]).unwrap()
}

const Z: [f64; 6] = [-1., 0., 1., -1., 0., 1.];
const CUTS: [f64; 4] = [-2., -0.5, 0.5, 2.];

#[test]
fn simultaneous_readers_share_one_build_and_reuse_storage_after_release() {
    let mut first = make_grid();
    let mut siblings = [first.fork(), first.fork(), first.fork(), first];
    let shared = Arc::clone(siblings[0].mesh.shared.as_ref().unwrap());
    let barrier = Barrier::new(4);
    let copies = thread::scope(|scope| {
        let handles: Vec<_> = siblings
            .iter()
            .map(|engine| {
                scope.spawn(|| {
                    barrier.wait();
                    engine.mesh.shared.as_ref().unwrap().snapshot(&Z).unwrap()
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().unwrap())
            .collect::<Vec<_>>()
    });
    assert_eq!(shared.builds.load(Relaxed), 1);
    assert!(copies.iter().all(|t| Arc::ptr_eq(t, &copies[0])));
    assert_eq!(Arc::strong_count(&copies[0]), 5);
    let cells = copies[0].cells.as_ptr();
    let vertices = copies[0].vertices.as_ptr();
    drop(copies);
    thread::scope(|scope| {
        for worker in &mut siblings {
            scope.spawn(|| {
                barrier.wait();
                worker.contours(&Z, &CUTS, Layers::Both).unwrap();
            });
        }
    });
    assert_eq!(shared.builds.load(Relaxed), 1);
    assert_eq!(Arc::strong_count(&shared.cache.read().unwrap()), 1);
    assert_eq!(siblings[0].input.z.capacity(), 0);
    for other in &siblings[1..] {
        assert_eq!(other.input.z.capacity(), 0);
        assert_ne!(siblings[0].mesh.hits.as_ptr(), other.mesh.hits.as_ptr());
        assert_ne!(siblings[0].mesh.bins.as_ptr(), other.mesh.bins.as_ptr());
        assert_ne!(
            siblings[0].mesh.points.crossings.as_ptr(),
            other.mesh.points.crossings.as_ptr()
        );
        assert_ne!(
            siblings[0].output.fills.as_ptr(),
            other.output.fills.as_ptr()
        );
    }
    let mut next = Z;
    next[0] = f64::NAN;
    for worker in &mut siblings {
        worker.contours(&next, &CUTS, Layers::Both).unwrap();
        next[0] = f64::INFINITY;
    }
    assert_eq!(shared.builds.load(Relaxed), 2);
    let snapshot = shared.cache.read().unwrap();
    assert_eq!(snapshot.cells.as_ptr(), cells);
    assert_eq!(snapshot.vertices.as_ptr(), vertices);
}

#[test]
fn old_reader_outlives_invalidation_and_first_worker() {
    let mut first = make_grid();
    let reference = first.contours(&Z, &CUTS, Layers::Both).unwrap().clone();
    let mut sibling = first.fork();
    let shared = sibling.mesh.shared.as_ref().unwrap();
    let old = shared.snapshot(&Z).unwrap();
    assert_eq!(shared.builds.load(Relaxed), 0);
    let changed = shared.snapshot(&[f64::NAN; 6]).unwrap();
    assert!(!Arc::ptr_eq(&old, &changed));
    assert!(changed.cells.is_empty());
    assert_eq!(old.cells.len(), 2);
    drop(first);
    assert_eq!(
        *sibling.contours(&Z, &CUTS, Layers::Both).unwrap(),
        reference
    );
}

#[test]
fn independent_masks_in_parallel_match_serial_and_do_not_mutate_snapshots() {
    let mut a = make_grid();
    let b = a.fork();
    let sync = Barrier::new(2);
    thread::scope(|scope| {
        for (index, mut engine) in [a, b].into_iter().enumerate() {
            let sync = &sync;
            scope.spawn(move || {
                let mut reference = make_grid();
                sync.wait();
                for step in 0..48 {
                    let mut z = Z;
                    z[(step + index) % 6] = f64::NAN;
                    let expected = reference.contours(&z, &CUTS, Layers::Both).unwrap();
                    assert_eq!(engine.contours(&z, &CUTS, Layers::Both).unwrap(), expected);
                }
            });
        }
    })
}

#[test]
fn failed_build_never_publishes_partial_topology() {
    let mut first =
        Engine::triangulation(vec![0., 1., 2.], vec![0.; 3], vec![[0, 1, 2]], None).unwrap();
    let mut reader = first.fork();
    assert_eq!(
        first.contours(&[1.; 3], &CUTS, Layers::Both),
        Err(Error::DegenerateCell)
    );
    let shared = Arc::clone(first.mesh.shared.as_ref().unwrap());
    assert!(!shared.cache.read().unwrap().complete);
    assert_eq!(
        reader.contours(&[1.; 3], &[0., 0.], Layers::Both),
        Err(Error::InvalidLevels)
    );
    assert_eq!(
        reader.contours(&[1.; 3], &CUTS, Layers::Both),
        Err(Error::DegenerateCell)
    );
    reader
        .contours(&[f64::NAN; 3], &CUTS, Layers::Both)
        .unwrap();
    assert_eq!(shared.builds.load(Relaxed), 1);
    assert_eq!(
        first.contours(&[1.; 3], &CUTS, Layers::Both),
        Err(Error::DegenerateCell)
    );
    assert!(!shared.cache.read().unwrap().complete);
}

#[test]
fn failed_extraction_releases_its_snapshot() {
    let mut a = make_grid();
    let mut b = a.fork();
    a.set_limits(Limits {
        max_vertices: 0,
        ..Default::default()
    });
    assert_eq!(a.contours(&Z, &CUTS, Layers::Both), Err(Error::VertexLimit));
    let shared = a.mesh.shared.as_ref().unwrap();
    assert_eq!(Arc::strong_count(&shared.cache.read().unwrap()), 1);
    b.contours(&Z, &CUTS, Layers::Both).unwrap();
    assert_eq!(shared.builds.load(Relaxed), 1);
}

#[test]
fn nested_forks_share_masked_triangles_and_inherit_limits_independently() {
    let mut mesh = Engine::triangulation(
        vec![0., 1., 0., 1.],
        vec![0., 0., 1., 1.],
        vec![[0, 1, 3], [0, 3, 2]],
        Some(vec![1, 0]),
    )
    .unwrap();
    let z = [0., 1., 0., 1.];
    mesh.set_limits(Limits {
        max_levels: 1,
        ..Limits::default()
    });
    let mut worker = mesh.fork();
    let mut nested = worker.fork();
    drop(mesh);
    worker.set_limits(Limits::default());
    assert_eq!(
        nested.contours(&z, &CUTS, Layers::Both),
        Err(Error::LevelLimit)
    );
    let out = worker.contours(&z, &CUTS, Layers::Both).unwrap();
    let line = nested.contours(&z, &[0.5], Layers::Lines).unwrap();
    assert_eq!(line.lines, [[0.5, 1.], [0.5, 0.5]]);
    assert_eq!(out.lines, line.lines);
    let shared = worker.mesh.shared.as_ref().unwrap();
    assert!(Arc::ptr_eq(shared, nested.mesh.shared.as_ref().unwrap()));
    assert_eq!(shared.builds.load(Relaxed), 1);
}

#[test]
fn borrowed_z_can_change_in_place_and_be_dropped_before_the_result() {
    let mut owner = make_grid();
    let mut worker = owner.fork();
    let mut z = Z.to_vec();
    let first = worker.contours(&z, &CUTS, Layers::Both).unwrap().clone();
    let shared = Arc::clone(worker.mesh.shared.as_ref().unwrap());
    assert_eq!(shared.builds.load(Relaxed), 1);
    z.reverse();
    let next = worker.contours(&z, &CUTS, Layers::Both).unwrap();
    assert_ne!(next, &first);
    assert_eq!(next, make_grid().contours(&z, &CUTS, Layers::Both).unwrap());
    assert_eq!(shared.builds.load(Relaxed), 1);
    z[0] = f64::NAN;
    let levels = CUTS.to_vec();
    let result = worker.contours(&z, &levels, Layers::Both).unwrap();
    let reference = make_grid()
        .contours(&z, &CUTS, Layers::Both)
        .unwrap()
        .clone();
    drop(z);
    drop(levels);
    drop(owner);
    assert_eq!(result, &reference);
    assert_eq!(shared.builds.load(Relaxed), 2);
    assert_eq!(worker.input.z.capacity(), 0);
    assert_eq!(worker.input.levels.capacity(), 0);
    assert_eq!(shared.source.z.capacity(), 0);
}

#[test]
fn invalid_lengths_and_failed_extractions_do_not_pin_z() {
    let mut grid = make_grid();
    for engine in [&mut grid.fork(), &mut grid] {
        for z in [&[][..], &Z[..5], &[1.; 7]] {
            assert_eq!(
                engine.contours(z, &CUTS, Layers::Both),
                Err(Error::InvalidShape)
            );
        }
        engine.set_limits(Limits {
            max_vertices: 0,
            ..Limits::default()
        });
        assert_eq!(
            engine.contours(&Z, &CUTS, Layers::Both),
            Err(Error::VertexLimit)
        );
        assert_eq!(engine.input.z.capacity(), 0);
        engine.set_limits(Limits::default());
        assert_eq!(
            engine.contours(&Z, &CUTS, Layers::Both).unwrap(),
            make_grid().contours(&Z, &CUTS, Layers::Both).unwrap()
        );
        assert_eq!(engine.input.z.capacity(), 0);
    }
}

#[test]
fn simultaneous_fields_with_equal_validity_do_not_cross_contaminate() {
    let mut a = make_grid();
    let b = a.fork();
    let shared = Arc::clone(b.mesh.shared.as_ref().unwrap());
    let barrier = Barrier::new(2);
    thread::scope(|scope| {
        for (mut worker, factor) in [(a, -1.), (b, 1.)] {
            let barrier = &barrier;
            scope.spawn(move || {
                let mut serial = make_grid();
                barrier.wait();
                for step in 0..64 {
                    let z = Z.map(|v| v * factor + f64::from(step) / 256.);
                    let result = worker.contours(&z, &CUTS, Layers::Both).unwrap();
                    assert_eq!(result, serial.contours(&z, &CUTS, Layers::Both).unwrap());
                }
            });
        }
    });
    assert_eq!(shared.builds.load(Relaxed), 1);
}
