//! Julia escape times and adaptive contour levels.
use plotters::style::RGBColor;
pub const CORAL: &[RGBColor] = &[
    RGBColor(14, 40, 62),
    RGBColor(20, 77, 100),
    RGBColor(27, 120, 138),
    RGBColor(53, 167, 162),
    RGBColor(138, 211, 176),
    RGBColor(226, 233, 174),
    RGBColor(255, 211, 144),
    RGBColor(250, 153, 109),
    RGBColor(224, 93, 96),
    RGBColor(164, 53, 89),
    RGBColor(95, 32, 77),
    RGBColor(63, 27, 82),
    RGBColor(69, 60, 124),
    RGBColor(43, 109, 152),
    RGBColor(16, 28, 56),
];
pub const ESCAPE: &[f64] = &[
    0., 2., 2.7, 3.5, 4.2, 5., 6.5, 8., 11., 15., 22., 38., 64., 96., 144., 194.,
];

// Start the colour ramp near the first visible escape time. Stretch it to
// the current iteration budget, preserving the full-view spacing at 1×.
// The minimum span keeps adjacent labels distinct at one decimal place.
pub fn julia_levels(levels: &mut [f64], samples: &[f64], limit: usize) {
    let min = samples.iter().copied().fold(f64::INFINITY, f64::min);
    let start = (min.floor() - 2.).clamp(0., limit as f64 - 32.);
    let span = (limit as f64 - start) / 192.;
    for (level, &base) in levels[1..].iter_mut().zip(&ESCAPE[1..]) {
        *level = (10. * (start + base * span)).round() / 10.;
    }
    *levels.last_mut().unwrap() = limit as f64 + 2.;
}

pub fn julia(x: f64, y: f64, phase: f64, limit: usize) -> f64 {
    let (mut a, mut b) = (0.034 * x, 0.034 * y);
    let (cr, ci) = (-0.8 + 0.055 * phase.sin(), 0.11 + 0.046 * phase.cos());
    for n in 0..limit {
        (a, b) = (a * a - b * b + cr, 2. * a * b + ci);
        let d = a * a + b * b;
        if d > 16. {
            // Continuous escape time avoids artificial bands at each iteration.
            return (n as f64 + 3. - (0.5 * d.ln()).log2()).max(0.01);
        }
    }
    limit as f64 + 1.
}
