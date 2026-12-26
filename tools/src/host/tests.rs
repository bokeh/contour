//! Tests of compiled exports and linear memory, independent of the native API.
use super::*;
use contour::Output;

const FIELD: &[f64] = &[0., 1., 0., 1.];
const AXIS: &[f64] = &[0., 1.];

fn limited_instance() -> (Store<wasmtime::StoreLimits>, Instance) {
    let module = Host::module();
    let limits = wasmtime::StoreLimitsBuilder::new()
        .memory_size(2 * 1024 * 1024)
        .build();
    let mut store = Store::new(module.engine(), limits);
    store.limiter(|limits| limits);
    let instance = Instance::new(&mut store, module, &[]).unwrap();
    (store, instance)
}

impl Host {
    fn configure(
        &mut self,
        x: &[f64],
        y: &[f64],
        z: &[f64],
        nx: i32,
        faces: &[[u32; 3]],
        mask: &[u8],
    ) -> u32 {
        let ptr = self.setup((
            z.len() as i32,
            nx,
            faces.len() as i32,
            x.len() as i32,
            y.len() as i32,
        ));
        let [xp, yp, zp, tp, mp] = self.words(ptr);
        self.write(xp, &floats(x));
        self.write(yp, &floats(y));
        self.write(zp, &floats(z));
        if !faces.is_empty() {
            self.write(
                tp,
                &faces
                    .iter()
                    .flatten()
                    .flat_map(|v| v.to_le_bytes())
                    .collect::<Vec<_>>(),
            );
            assert!(self.read::<1>(mp, faces.len()).iter().all(|b| b == &[0]));
            if !mask.is_empty() {
                self.write(mp, mask);
            }
        }
        zp
    }

    fn grid(&mut self) -> u32 {
        self.configure(AXIS, AXIS, FIELD, 2, &[], &[])
    }

    fn output(&mut self, thresholds: &[f64], flags: i32) -> Output {
        self.thresholds(thresholds);
        let ptr = self.run(flags);
        let desc = self.words::<14>(ptr);
        let offsets = |i: usize| {
            self.read::<4>(desc[i], desc[i + 1] as usize)
                .iter()
                .copied()
                .map(u32::from_le_bytes)
                .collect()
        };
        let xy = |i: usize| {
            self.read::<8>(desc[i], 2 * desc[i + 1] as usize)
                .as_chunks::<2>()
                .0
                .iter()
                .map(|p| p.map(f64::from_le_bytes))
                .collect()
        };
        Output {
            lines: xy(0),
            paths: offsets(2),
            levels: offsets(4),
            fills: xy(6),
            rings: offsets(8),
            polygons: offsets(10),
            bands: offsets(12),
        }
    }

    fn size(&self) -> usize {
        self.memory.data_size(&self.store)
    }
}

#[test]
fn import_free_module_and_typed_signatures() {
    Host::load();
}

#[test]
fn impossible_sizes_fail_before_allocation() {
    let mut h = Host::load();
    let size = h.size();
    for shape in [(-1, 0, 0, -1, -1), (4, 2, 1, 2, 2), (3, 0, -1, 3, 3)] {
        assert_eq!(h.setup(shape), -8);
    }
    assert_eq!(h.levels.call(&mut h.store, -1).unwrap(), -8);
    assert_eq!(size, h.size());
}

#[test]
fn impossible_cell_storage_fails_before_any_allocation() {
    // Keep this regression safe even if a future change removes the size guard.
    let (mut store, instance) = limited_instance();
    let setup = instance
        .get_typed_func::<Shape, i32>(&mut store, "setup")
        .unwrap();
    let memory = instance.get_memory(&mut store, "memory").unwrap();
    let initial = memory.data_size(&store);
    for shape in [(1 << 26, 8192, 0, 8192, 8192), (3, 0, 1 << 26, 3, 3)] {
        assert_eq!(setup.call(&mut store, shape).unwrap(), -8);
        assert_eq!(memory.data_size(&store), initial);
    }
}

#[test]
fn an_allocation_trap_requires_a_new_instance() {
    let (mut store, instance) = limited_instance();
    let setup = instance
        .get_typed_func::<Shape, i32>(&mut store, "setup")
        .unwrap();
    assert!(setup.call(&mut store, (4, 2, 0, 2, 2)).unwrap() > 0);
    // This shape is representable, but exceeds this store's memory allowance.
    assert!(setup
        .call(&mut store, (1 << 20, 1024, 0, 1024, 1024))
        .is_err());
    assert!(setup.call(&mut store, (4, 2, 0, 2, 2)).is_err());
    let mut fresh = Host::load();
    fresh.grid();
    assert_eq!(fresh.output(&[0.5], 1).lines.len(), 2);
}

#[test]
fn limits_are_local_to_an_instance_and_survive_setup() {
    let mut a = Host::load();
    let mut b = Host::load();
    a.set_limits.call(&mut a.store, (1, 1, 1)).unwrap();
    a.grid();
    b.grid();
    let size = a.size();
    assert_eq!(a.levels.call(&mut a.store, 1_000_000).unwrap(), -11);
    assert_eq!(size, a.size());
    a.thresholds(&[0.5]);
    assert_eq!(a.run(1), -9);
    a.set_limits.call(&mut a.store, (2, 0, 1)).unwrap();
    assert_eq!(a.run(1), -10);
    let expected = b.output(&[0.5], 1);
    a.set_limits.call(&mut a.store, (2, 1, 0)).unwrap();
    assert_eq!(a.run(1), -11);
    a.set_limits.call(&mut a.store, (2, 1, 1)).unwrap();
    assert!(a.run(1) > 0);
    assert_eq!(a.output(&[0.5], 1).lines, expected.lines);
}

#[test]
fn reshape_at_same_length() {
    let mut h = Host::load();
    let (a, b, z) = (&[0., 1., 2.], AXIS, &[0., 1., 2., 0., 1., 2.]);
    h.configure(a, b, z, 3, &[], &[]);
    let before = h.output(&[0.5, 1.5], 3);
    h.configure(b, a, z, 2, &[], &[]);
    assert_ne!(before.lines, h.output(&[0.5, 1.5], 3).lines);
    h.configure(a, b, z, 3, &[], &[]);
    assert_eq!(before.lines, h.output(&[0.5, 1.5], 3).lines);
}

#[test]
fn open_and_close_a_hole_without_setup() {
    let mut h = Host::load();
    let a = &[0., 1., 2., 3., 4.];
    let zp = h.configure(a, a, &[1.; 25], 5, &[], &[]);
    let full = h.output(&[0., 2.], 3);
    for missing in [f64::INFINITY, -f64::INFINITY, f64::NAN] {
        h.write(zp + 8 * 12, &missing.to_le_bytes());
        assert_eq!(h.output(&[0., 2.], 3).polygons, [0, 2]);
        h.write(zp + 8 * 12, &1_f64.to_le_bytes());
        assert_eq!(h.output(&[0., 2.], 3).fills, full.fills);
    }
}

#[test]
fn exact_line_and_clipped_ring() {
    let mut h = Host::load();
    h.configure(&[0., 2.], &[0., 3.], &[0., 2., 0., 2.], 2, &[], &[]);
    let o = h.output(&[0.5, 1.5], 3);
    assert_eq!(o.lines, [[0.5, 3.], [0.5, 0.], [1.5, 3.], [1.5, 0.]]);
    assert_eq!(o.paths, [0, 2, 4]);
    assert_eq!(o.levels, [0, 1, 2]);
    assert_eq!(
        o.fills,
        [[0.5, 3.], [0.5, 0.], [1.5, 0.], [1.5, 3.], [0.5, 3.]]
    );
    assert_eq!(o.rings, [0, 5]);
    assert_eq!(o.polygons, [0, 1]);
    assert_eq!(o.bands, [0, 1]);
}

#[test]
fn hole_and_empty_band_offsets() {
    let mut h = Host::load();
    let a = &[0., 1., 2., 3., 4.];
    let mut z = [1.; 25];
    z[12] = f64::NAN;
    h.configure(a, a, &z, 5, &[], &[]);
    let o = h.output(&[-1., 0., 2., 3.], 3);
    assert!(o.lines.is_empty());
    assert_eq!(o.paths, [0]);
    assert_eq!(o.levels, [0; 5]);
    assert_eq!(o.rings, [0, 17, 22]);
    assert_eq!(o.polygons, [0, 2]);
    assert_eq!(o.bands, [0, 0, 1, 1]);
    assert_eq!(o.fills[0], o.fills[16]);
    assert_eq!(o.fills[17], o.fills[21]);
    for p in [[1., 2.], [2., 1.], [2., 3.], [3., 2.]] {
        assert!(o.fills[17..].contains(&p));
    }
}

#[test]
fn changing_hole_counts_match_native_rings_and_parents() {
    const NX: usize = 60;
    let x: Vec<_> = (0..NX).map(|i| i as f64).collect();
    let y = [0., 1., 2., 3., 4.];
    let levels = [-1., 0., 2., 3.];
    let mut z = [1.; 5 * NX];
    // Split the grid into two shells. One hole stays on the left as the
    // right shell crosses the threshold for batched containment checks.
    for row in z.as_chunks_mut::<NX>().0 {
        row[6] = f64::NAN;
    }
    z[2 * NX + 2] = f64::NAN;
    let mut h = Host::load();
    let zp = h.configure(&x, &y, &z, NX as i32, &[], &[]);
    let mut native = contour::Engine::grid(NX, y.len(), x, y.to_vec()).unwrap();
    for count in [14, 15, 16, 17, 14] {
        for i in 0..17 {
            z[2 * NX + 9 + 3 * i] = if i < count { f64::NAN } else { 1. };
        }
        h.write(zp, &floats(&z));
        let actual = h.output(&levels, 2);
        let expected = native
            .contours(&z, &levels, contour::Layers::Fills)
            .unwrap();
        assert_eq!(actual.polygons, [0, 2, count as u32 + 3]);
        assert_eq!(actual.fills, expected.fills);
        assert_eq!(actual.rings, expected.rings);
        assert_eq!(actual.polygons, expected.polygons);
        assert_eq!(actual.bands, expected.bands);
    }
}

#[test]
fn setup_clears_old_mask() {
    let mut h = Host::load();
    let faces = &[[0, 1, 3], [0, 3, 2]];
    let y = &[0., 0., 1., 1.];
    h.configure(FIELD, y, FIELD, 0, faces, &[1, 0]);
    assert_eq!(h.output(&[0.5], 3).lines, [[0.5, 1.], [0.5, 0.5]]);
    h.configure(FIELD, y, FIELD, 0, faces, &[]);
    assert_eq!(
        h.output(&[0.5], 3).lines,
        [[0.5, 1.], [0.5, 0.5], [0.5, 0.]]
    );
}

#[test]
fn mixed_axes_and_matrices() {
    let mut h = Host::load();
    h.configure(&[0., 2., 1., 3.], &[1., 5.], &[0., 2., 0., 2.], 2, &[], &[]);
    assert_eq!(h.output(&[1.], 3).lines, [[2., 5.], [1., 1.]]);
}

#[test]
fn reuse_samples_and_retain_independent_copies() {
    let mut h = Host::load();
    let zp = h.grid();
    let before = h.output(&[0.25], 3);
    h.write(zp, &floats(&[0., 0., 1., 1.]));
    assert_eq!(h.output(&[0.5], 3).lines, [[0., 0.5], [1., 0.5]]);
    h.write(zp, &floats(&[0., 0., 1., f64::INFINITY]));
    assert_eq!(h.output(&[0.5], 3).lines, [[0., 0.5], [0.5, 0.5]]);
    assert_eq!(before.lines, [[0.25, 1.], [0.25, 0.]]);
}

#[test]
fn memory_grows_then_accepts_a_small_mesh() {
    let mut h = Host::load();
    let initial = h.size();
    let a: Vec<_> = (0..256).map(f64::from).collect();
    h.configure(&a, &a, &a.repeat(256), 256, &[], &[]);
    let configured = h.size();
    let o = h.output(&[127.5], 1);
    assert!(h.size() > configured && configured > initial);
    assert_eq!(
        o.lines,
        a.iter().rev().map(|&y| [127.5, y]).collect::<Vec<_>>()
    );
    assert_eq!(o.paths, [0, 256]);
    assert_eq!(o.levels, [0, 1]);
    h.configure(
        &[0., 1., 0.],
        &[0., 0., 1.],
        &[0., 2., 0.],
        0,
        &[[0, 1, 2]],
        &[],
    );
    assert_eq!(h.output(&[1.], 3).lines, [[0.5, 0.5], [0.5, 0.]]);
}

#[test]
fn omitted_layers_have_zero_offsets() {
    let mut h = Host::load();
    h.grid();
    for o in [h.output(&[0.25, 0.75], 1), h.output(&[0.5], 3)] {
        assert!(o.fills.is_empty());
        assert_eq!(o.rings, [0]);
        assert_eq!(o.polygons, [0]);
        assert_eq!(o.bands, [0]);
    }
    let o = h.output(&[0.25, 0.75], 2);
    assert!(o.lines.is_empty());
    assert_eq!(o.paths, [0]);
    assert_eq!(o.levels, [0]);
}

#[test]
fn bad_requests_recover_without_a_trap() {
    let mut h = Host::load();
    h.grid();
    for (levels, flags) in [
        (&[1.][..], 5),
        (&[], 3),
        (&[1.], 2),
        (&[1.], 0),
        (&[2., 1.], 3),
        (&[1., 1.], 3),
        (&[f64::NAN], 1),
    ] {
        h.thresholds(levels);
        assert_eq!(h.run(flags), -7);
    }
    assert_eq!(h.output(&[0.5], 3).lines.len(), 2);
}

#[test]
fn bad_mesh_then_success_in_the_same_instance() {
    let mut h = Host::load();
    assert_eq!(h.setup((6, 4, 0, 4, 2)), -8);
    h.configure(&[0., f64::NAN], AXIS, &[1.; 4], 2, &[], &[]);
    h.thresholds(&[0.]);
    assert_eq!(h.run(3), -1);
    for (faces, error) in [
        (&[[0, 1, u32::MAX]][..], -2),
        (&[[0, 0, 1]], -3),
        (&[[0, 1, 2], [2, 1, 0]], -4),
    ] {
        h.configure(&[0., 1., 0.], &[0., 0., 1.], &[0., 1., 0.], 0, faces, &[]);
        h.thresholds(&[0.5]);
        assert_eq!(h.run(3), error);
    }
    h.grid();
    assert_eq!(h.output(&[0.5], 3).lines.len(), 2);
}

#[test]
fn isolated_instances() {
    let mut h = Host::load();
    h.grid();
    let before = h.output(&[0.5], 3);
    let mut other = Host::load();
    other.setup((4, 2, 0, 2, 2));
    other.thresholds(&[0.]);
    assert_eq!(other.run(1), -3);
    assert_eq!(h.output(&[0.5], 3).lines, before.lines);
}
