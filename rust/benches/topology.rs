//! Stress topology and level scaling hidden by the smooth oscillating field.
use contour::{Engine, Layers};
use std::hint::black_box;
use std::time::Instant;

fn measure(case: &str, count: usize, mut run: impl FnMut()) {
    run();
    let mut samples = [0.; 7];
    for value in &mut samples {
        let start = Instant::now();
        run();
        *value = start.elapsed().as_secs_f64() * 1000.;
    }
    samples.sort_by(f64::total_cmp);
    println!("{case},{count},{:.6}", samples[3]);
}

// A single straight line keeps output small so the first extraction
// measures the cost of building a large grid alongside the march.
fn grid_setup() {
    let n = 1024;
    let axis: Vec<_> = (0..n).map(|v| v as f64).collect();
    let z = axis.repeat(n);
    let grid = || Engine::grid(n, n, axis.clone(), axis.clone()).unwrap();
    let line = |mesh: &mut Engine| {
        let out = mesh.contours(&z, &[511.5], Layers::Lines).unwrap();
        assert_eq!(black_box(&out.lines).len(), n);
    };
    measure("grid_fresh", n * n, || line(&mut grid()));
    let mut mesh = grid();
    measure("grid_reused", n * n, || line(&mut mesh));
}

fn main() {
    println!("case,count,median_ms");
    // The ordering of a high-degree vertex affects adjacency construction.
    for n in [256_u32, 1024, 4096] {
        for hub in [0, n] {
            let mut x = Vec::new();
            let mut y = Vec::new();
            let mut faces = Vec::new();
            for i in 0..n {
                let angle = std::f64::consts::TAU * f64::from(i) / f64::from(n);
                x.push(angle.cos());
                y.push(angle.sin());
                let start = u32::from(hub == 0);
                faces.push([hub, start + i, start + (i + 1) % n]);
            }
            x.insert(hub as usize, 0.);
            y.insert(hub as usize, 0.);
            let mut z = vec![0.; x.len()];
            z[hub as usize] = 1.;
            let case = if hub == 0 { "fan_first" } else { "fan_last" };
            measure(case, n as usize, || {
                let mut mesh =
                    Engine::triangulation(x.clone(), y.clone(), faces.clone(), None).unwrap();
                let out = mesh.contours(&z, &[0.5], Layers::Lines).unwrap();
                assert_eq!(black_box(&out.lines).len(), n as usize + 1);
            });
        }
    }

    grid_setup();

    // Each 6 x 6 tile has a raised square with a single low central vertex.
    for side in [8, 16, 32] {
        let n = side * 6;
        let axis: Vec<_> = (0..n).map(|v| v as f64).collect();
        let mut mesh = Engine::grid(n, n, axis.clone(), axis).unwrap();
        let mut z = vec![0.; n * n];
        for (i, h) in z.iter_mut().enumerate() {
            let (x, y) = (i % n % 6, i / n % 6);
            if x > 0 && y > 0 && (x, y) != (3, 3) {
                *h = 1.;
            }
        }
        measure("holes", side * side, || {
            let out = mesh.contours(&z, &[0.5, 1.5], Layers::Fills).unwrap();
            assert_eq!(black_box(&out.polygons).len(), side * side + 1);
            assert_eq!(out.rings.len(), 2 * side * side + 1);
        });
    }

    // Noise creates both many small shells and holes in large exteriors.
    // Keep the seed fixed and input generation outside the timed calls.
    for n in [64, 128, 256, 512] {
        let axis: Vec<_> = (0..n).map(|v| v as f64).collect();
        let mut mesh = Engine::grid(n, n, axis.clone(), axis).unwrap();
        let mut state = 42_u64;
        let z: Vec<_> = (0..n * n)
            .map(|_| {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                (state >> 11) as f64 / (1_u64 << 53) as f64
            })
            .collect();
        for (case, layers) in [
            ("noise_lines", Layers::Lines),
            ("noise_fills", Layers::Fills),
        ] {
            let levels = [0.25, 0.5, 0.75];
            let out = mesh.contours(&z, &levels, layers).unwrap();
            let counts = (out.lines.len(), out.fills.len(), out.rings.len());
            measure(case, n * n, || {
                let out = black_box(mesh.contours(&z, &levels, layers).unwrap());
                assert_eq!((out.lines.len(), out.fills.len(), out.rings.len()), counts);
            });
        }
    }

    // Missing samples increase the domain boundary independently of the
    // smooth field. Vary levels over the same range for each fixed mask.
    let n = 512_usize;
    for percent in [0, 1, 5] {
        let axis: Vec<_> = (0..n).map(|v| v as f64).collect();
        let mut mesh = Engine::grid(n, n, axis.clone(), axis).unwrap();
        let z: Vec<_> = (0..n * n)
            .map(|i| {
                if i.wrapping_mul(2654435761) % 100 < percent {
                    f64::NAN
                } else {
                    ((i % n) as f64 * 0.01).sin() * ((i / n) as f64 * 0.01).cos()
                }
            })
            .collect();
        for count in [9, 64, 256] {
            let levels: Vec<_> = (0..count)
                .map(|i| -1. + 2. * i as f64 / (count - 1) as f64)
                .collect();
            for (name, layers) in [("lines", Layers::Lines), ("fills", Layers::Fills)] {
                let case = format!("mask_{percent}_{count}_{name}");
                let out = mesh.contours(&z, &levels, layers).unwrap();
                let counts = (out.lines.len(), out.fills.len(), out.rings.len());
                measure(&case, n * n, || {
                    let out = black_box(mesh.contours(&z, &levels, layers).unwrap());
                    assert_eq!((out.lines.len(), out.fills.len(), out.rings.len()), counts);
                });
            }
        }
    }
}
