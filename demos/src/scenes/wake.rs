//! Vortex street and the optional disturbance.
use plotters::style::RGBColor;
use std::f64::consts::TAU;
pub const FLOW: &[RGBColor] = &[
    RGBColor(26, 47, 94),
    RGBColor(38, 83, 143),
    RGBColor(57, 137, 178),
    RGBColor(107, 184, 202),
    RGBColor(179, 221, 223),
    RGBColor(229, 239, 233),
    RGBColor(252, 237, 213),
    RGBColor(253, 207, 153),
    RGBColor(249, 159, 97),
    RGBColor(229, 103, 69),
    RGBColor(184, 58, 61),
    RGBColor(121, 25, 52),
];
pub const VORTICITY: &[f64] = &[
    -2., -0.85, -0.6, -0.35, -0.15, -0.04, 0., 0.04, 0.15, 0.35, 0.6, 0.85, 2.,
];

#[derive(Clone, Copy, PartialEq)]
pub struct Eddy {
    pub center: [f64; 2],
    pub strength: f64,
}

impl Eddy {
    pub fn advance(mut self, seconds: f64) -> Option<Self> {
        // One wavelength travels 36 units in six seconds.
        self.center[0] += 6. * seconds;
        self.strength -= seconds / 6.;
        (self.strength > 0. && self.center[0] < 62.).then_some(self)
    }
}

pub fn wake(mut x: f64, mut y: f64, phase: f64, eddy: Option<Eddy>) -> f64 {
    if (x + 33.).hypot(y) < 6. {
        return f64::NAN;
    }
    let mut disturbance = 0.;
    if let Some(Eddy {
        center: [cx, cy],
        strength,
    }) = eddy
    {
        let (dx, dy) = (x - cx, y - cy);
        let r2 = (dx * dx + dy * dy) / 12_f64.powi(2);
        if r2 < 1. {
            // Twist the sampled wake locally. A small core with counter-
            // rotating outer flow makes the eddy visible in still water too.
            let envelope = cy.signum() * strength * (1. - r2).powi(3);
            let (s, c) = (-1.5 * envelope).sin_cos();
            x = cx + c * dx - s * dy;
            y = cy + s * dx + c * dy;
            disturbance = 0.26 * envelope * (1. - 5. * r2);
        }
    }
    let u = x + 33.;
    // Wrap a pair of shear layers around staggered cores. Evaluating one
    // wavelength per row keeps the illustrative wake periodic as it advects.
    let turn = TAU * u / 36. - phase;
    let width = 6. + 0.036 * u.max(0.);
    let row = |sign: f64| {
        let dx = turn + sign * TAU / 4.;
        let (along, across) = dx.sin_cos();
        let scale = 36. / (TAU * width);
        let a = along * scale;
        let b = (sign * y - 6. - 0.04 * u - 1.3 * turn.sin()) / width;
        // Periodic chord distance avoids a cut between successive vortices.
        let r2 = 2. * scale * scale * (1. - across) + b * b;
        let (sin, cos) = (5.0 * (-0.84 * r2).exp()).sin_cos();
        let d = b * cos - a * sin;
        let core = (-2.6 * r2).exp();
        let filament = (-9. * (d - 0.18).powi(2) - 0.52 * r2).exp();
        core + 0.50 * filament
    };
    let fade = (u / 8.).clamp(0., 1.);
    let shear = 0.09 * (y / 7.).tanh() * (-y * y / 300.).exp();
    shear + fade * (row(1.) - row(-1.)) + disturbance
}
