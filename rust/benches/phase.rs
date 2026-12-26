//! Read the exact same samples as the Wasmtime and JavaScript benchmarks.
//! Time only field replacement and extraction. Exclude disk IO and validation.
use contour::{Engine, Layers};
use std::hint::black_box;
use std::time::Instant;

fn read<const N: usize, T>(key: &str, field: &str, decode: impl Fn([u8; N]) -> T) -> Vec<T> {
    let bytes = std::fs::read(format!("../target/data/{key}-{field}.bin"))
        .expect("Generate fixtures with the prepare binary first");
    let (items, tail) = bytes.as_chunks::<N>();
    assert!(tail.is_empty());
    items.iter().copied().map(decode).collect()
}

fn main() {
    let levels: Vec<_> = (2..=10).map(|i| f64::from(i * 10)).collect();
    println!("case,host,phase,flags,ms,line_points,fill_points");
    let cases = std::fs::read_to_string("../target/data/cases.csv")
        .expect("Generate fixtures with the prepare binary first");
    for row in cases.lines().skip(1) {
        let key = row.split(',').next().unwrap();
        let grid = key.starts_with("grid-");
        assert!(grid || key.starts_with("tri-"), "Unknown fixture {key}");
        let samples = |field| read(key, field, f64::from_le_bytes);
        let (x, y) = (samples("x"), samples("y"));
        let mut engine = if grid {
            Engine::grid(x.len(), y.len(), x, y)
        } else {
            let faces = read(key, "triangles", |bytes: [u8; 12]| {
                std::array::from_fn(|i| {
                    u32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap())
                })
            });
            Engine::triangulation(x, y, faces, None)
        }
        .unwrap();
        for phase in (5..=80).step_by(5) {
            let z = read(key, &phase.to_string(), f64::from_le_bytes);
            // Rotate the order so that one layer does not always run first.
            let mut order = [(1, Layers::Lines), (2, Layers::Fills), (3, Layers::Both)];
            order.rotate_left(phase / 5 % 3);
            for (flags, layers) in order {
                let start = Instant::now();
                let out = black_box(engine.contours(&z, &levels, layers).unwrap());
                let ms = start.elapsed().as_secs_f64() * 1000.;
                assert_eq!(out.lines.is_empty(), flags & 1 == 0);
                assert_eq!(out.fills.is_empty(), flags & 2 == 0);
                if phase > 20 {
                    println!(
                        "{key},native,{phase},{flags},{ms:.6},{},{}",
                        out.lines.len(),
                        out.fills.len()
                    );
                }
            }
        }
    }
}
