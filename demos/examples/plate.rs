//! Sample a synthetic temperature field on a plate with an unmeshed bore.
mod common;
use contour::{Engine, Layers};
use contour_demo::graded::thermal_plate;
use contour_demo::plate::{temperature, HEAT};
use contour_tools::{Plate, LEVELS};

fn main() -> Result<(), common::Error> {
    let source = [18., 10.];
    let Plate { x, y, faces } = thermal_plate(54, source);
    let z: Vec<_> = x
        .iter()
        .zip(&y)
        .map(|(&x, &y)| temperature(x, y, source))
        .collect();
    // Save plot coordinates before moving the mesh into the engine.
    let triangles: Vec<_> = faces
        .iter()
        .map(|face| face.map(|i| [x[i as usize], y[i as usize]]))
        .collect();
    let mut engine = Engine::triangulation(x, y, faces, None)?;
    let contours = engine.contours(&z, &LEVELS, Layers::Both)?;
    common::draw(
        "plate",
        "Temperature across a perforated plate",
        &format!(
            "Synthetic temperature (°C)   /   {} triangles   /   {} vertex samples",
            triangles.len(),
            z.len()
        ),
        &LEVELS,
        HEAT,
        contours,
        &triangles,
    )
}
