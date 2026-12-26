//! Compare all counts before reporting warm medians for each layer.
use contour_tools::SIZES;
use std::collections::BTreeMap;
use std::fs;

fn main() {
    let mut samples = BTreeMap::new();
    let mut reference = None;
    for path in std::env::args().skip(1) {
        let mut counts = BTreeMap::new();
        let content = fs::read_to_string(&path).unwrap();
        for row in content.lines().skip(1) {
            let [case, host, phase, flags, ms, lines, fills]: [&str; 7] =
                row.split(',').collect::<Vec<_>>().try_into().unwrap();
            let layer = flags.parse::<usize>().unwrap();
            let counts_key = (case.to_owned(), phase.parse::<usize>().unwrap(), layer);
            assert!(counts
                .insert(
                    counts_key,
                    (
                        lines.parse::<usize>().unwrap(),
                        fills.parse::<usize>().unwrap()
                    )
                )
                .is_none());
            let layers = samples
                .entry((case.to_owned(), host.to_owned()))
                .or_insert_with(|| [vec![], vec![], vec![]]);
            layers[layer - 1].push(ms.parse::<f64>().unwrap());
        }
        assert_eq!(counts.len(), SIZES.len() * 2 * 12 * 3, "{path}");
        for ((case, phase, layer), &(lines, fills)) in &counts {
            let both = counts[&(case.clone(), *phase, 3)];
            assert_eq!(lines, if layer & 1 != 0 { both.0 } else { 0 });
            assert_eq!(fills, if layer & 2 != 0 { both.1 } else { 0 });
        }
        assert_eq!(&counts, reference.get_or_insert(counts.clone()), "{path}");
    }
    assert!(!samples.is_empty(), "Pass one or more phase CSVs");
    println!("case,host,lines_ms,fills_ms,both_ms");
    for ((case, host), layers) in samples {
        let [a, b, c] = layers.map(|mut values| {
            assert_eq!(values.len(), 12);
            values.sort_by(f64::total_cmp);
            (values[5] + values[6]) / 2.
        });
        println!("{case},{host},{a:.3},{b:.3},{c:.3}");
    }
}
