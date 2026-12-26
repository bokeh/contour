use plotters::style::RGBColor;
// Kirsch solution for a traction-free bore with two perpendicular remote
// loads. Resolve stresses in polar coordinates, then compute the plane-stress
// von Mises ratio. A value of one is the stress far from the bore.
pub const TENSION: f64 = 100.; // MPa

pub fn stress(x: f64, y: f64, angle: f64, transverse: f64) -> f64 {
    let (s, c) = (2. * (y.atan2(x) - angle)).sin_cos();
    let q = 64. / (x * x + y * y);
    let mean = (TENSION + transverse) / 2.;
    let dev = (TENSION - transverse) / 2.;
    let radial = mean * (1. - q) + dev * (1. - 4. * q + 3. * q * q) * c;
    let hoop = mean * (1. + q) - dev * (1. + 3. * q * q) * c;
    let shear = -dev * (1. + 2. * q - 3. * q * q) * s;
    let equivalent = |a: f64, b: f64, t: f64| (a * a - a * b + b * b + 3. * t * t).sqrt();
    equivalent(radial, hoop, shear) / equivalent(TENSION, transverse, 0.)
}

pub const STRESS: &[f64] = &[
    0., 0.5, 0.75, 0.85, 0.92, 0.97, 1., 1.03, 1.08, 1.15, 1.25, 1.45, 1.7, 2., 2.5, 3.1,
];
pub const LOAD: &[RGBColor] = &[
    RGBColor(28, 31, 78),
    RGBColor(42, 54, 121),
    RGBColor(41, 90, 156),
    RGBColor(35, 132, 173),
    RGBColor(55, 166, 177),
    RGBColor(110, 198, 184),
    RGBColor(175, 221, 184),
    RGBColor(228, 235, 178),
    RGBColor(253, 224, 141),
    RGBColor(255, 188, 103),
    RGBColor(248, 141, 73),
    RGBColor(230, 89, 58),
    RGBColor(199, 46, 58),
    RGBColor(151, 23, 62),
    RGBColor(95, 17, 58),
];
