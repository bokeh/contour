//! Two coherent wave sources on a regular grid, sampled in row-major order.
mod common;
use contour::{Engine, Layers};
use contour_demo::waves::{displacement, WAVE, WAVE_LEVELS};
use contour_tools::axis;

fn main() -> Result<(), common::Error> {
    let x = axis(50., 401);
    let y = axis(35., 281);
    let mut z = Vec::with_capacity(x.len() * y.len());
    for &v in &y {
        for &u in &x {
            z.push(displacement(u, v, 0.));
        }
    }
    let mut engine = Engine::grid(x.len(), y.len(), x, y)?;
    let contours = engine.contours(&z, WAVE_LEVELS, Layers::Both)?;
    common::draw(
        "waves",
        "Interference from two wave sources",
        "Relative displacement   /   401 × 281 grid   /   Bold lines mark zero displacement",
        WAVE_LEVELS,
        WAVE,
        contours,
        &[],
    )
}
