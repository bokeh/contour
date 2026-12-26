//! Write shared, little-endian fixtures. Generation is outside all timers.
use contour_tools::{axis, plate, Plate, SIZES};
use std::fs::{self, File};
use std::io::{BufWriter, Write};

fn write<const N: usize>(key: &str, field: &str, values: impl Iterator<Item = [u8; N]>) {
    let mut file = BufWriter::new(File::create(format!("target/data/{key}-{field}.bin")).unwrap());
    for value in values {
        file.write_all(&value).unwrap();
    }
    file.flush().unwrap();
}

fn main() {
    fs::create_dir_all("target/data").unwrap();
    let mut cases = File::create("target/data/cases.csv").unwrap();
    writeln!(cases, "case,vertices,cells").unwrap();
    for (nx, ny) in SIZES {
        for kind in ["grid", "tri"] {
            let key = format!("{kind}-{nx}");
            let grid = kind == "grid";
            let (x, y, n, cells) = if grid {
                (axis(50., nx), axis(35., ny), nx * ny, (nx - 1) * (ny - 1))
            } else {
                let Plate { x, y, faces } = plate(nx);
                write(
                    &key,
                    "triangles",
                    faces.iter().flatten().map(|i| i.to_le_bytes()),
                );
                let n = x.len();
                (x, y, n, faces.len())
            };
            println!("{key}   {n} vertices   {cells} cells");
            writeln!(cases, "{key},{n},{cells}").unwrap();
            write(&key, "x", x.iter().map(|v| v.to_le_bytes()));
            write(&key, "y", y.iter().map(|v| v.to_le_bytes()));
            for phase in (5..=80).step_by(5) {
                let angle = f64::from(phase).to_radians();
                let field = (0..n).map(|i| {
                    let (x, y) = if grid {
                        (x[i % nx], y[i / nx])
                    } else {
                        (x[i], y[i])
                    };
                    let z = if grid && x * x + y * y < 64. {
                        f64::NAN
                    } else {
                        60. + 37. * (0.63 * x + 0.1 * y + angle).cos() * (0.85 * y).sin() + 0.04 * x
                    };
                    z.to_le_bytes()
                });
                write(&key, &phase.to_string(), field);
            }
        }
    }
}
