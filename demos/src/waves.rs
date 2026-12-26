//! Superposed waves from two sources.
use plotters::style::RGBColor;
pub const WAVE: &[RGBColor] = &[
    RGBColor(12, 42, 82),
    RGBColor(18, 84, 126),
    RGBColor(29, 137, 165),
    RGBColor(85, 188, 192),
    RGBColor(173, 226, 212),
    RGBColor(250, 244, 211),
    RGBColor(255, 204, 142),
    RGBColor(250, 144, 98),
    RGBColor(217, 79, 73),
    RGBColor(146, 36, 65),
];
pub fn displacement(u: f64, v: f64, phase: f64) -> f64 {
    let wave = |dx: f64, dy: f64| {
        let r = dx.hypot(dy);
        (0.47 * r + phase).cos() * (-r / 55.).exp()
    };
    wave(u + 17., v - 7.) + wave(u - 17., v + 7.)
}
pub const WAVE_LEVELS: &[f64] = &[-1.6, -1., -0.75, -0.5, -0.25, 0., 0.25, 0.5, 0.75, 1., 1.6];
