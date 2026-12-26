//! Time only a sample copy and a synchronous Wasmtime call.
use contour_tools::{host::Host, LEVELS};
use std::fs;
use std::time::Instant;

fn main() {
    println!("case,host,phase,flags,ms,line_points,fill_points");
    let cases = fs::read_to_string("target/data/cases.csv")
        .expect("Generate the fixtures with the prepare binary");
    for row in cases.lines().skip(1) {
        let mut fields = row.split(',');
        let key = fields.next().unwrap();
        let n: i32 = fields.next().unwrap().parse().unwrap();
        let cells: i32 = fields.next().unwrap().parse().unwrap();
        let read = |name: &str| fs::read(format!("target/data/{key}-{name}.bin")).unwrap();
        let (x, y) = (read("x"), read("y"));
        let (lx, ly) = ((x.len() / 8) as i32, (y.len() / 8) as i32);
        let (nx, nt) = if key.starts_with("grid-") {
            (lx, 0)
        } else {
            (0, cells)
        };
        let mut host = Host::load();
        let ptr = host.setup((n, nx, nt, lx, ly));
        let [xp, yp, zp, tp, _] = host.words(ptr);
        host.write(xp, &x);
        host.write(yp, &y);
        if nt > 0 {
            host.write(tp, &read("triangles"));
        }
        host.thresholds(&LEVELS);
        for phase in (5..=80).step_by(5) {
            let z = read(&phase.to_string());
            assert_eq!(z.len(), n as usize * 8);
            for j in 0..3 {
                let flags = (phase / 5 + j) % 3 + 1;
                let start = Instant::now();
                host.write(zp, &z);
                let ptr = host.run(flags);
                let ms = start.elapsed().as_secs_f64() * 1000.;
                let desc = host.words::<14>(ptr);
                if phase > 20 {
                    println!(
                        "{key},wasmtime,{phase},{flags},{ms:.6},{},{}",
                        desc[1], desc[7]
                    );
                }
            }
        }
    }
}
