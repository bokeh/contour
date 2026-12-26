//! Trace one isoline on a grid, then reuse the grid with new samples.
use contour::{Engine, Layers};

fn main() -> contour::Result<()> {
    let x = vec![0., 1., 2.];
    let y = vec![0., 1.];
    let mut grid = Engine::grid(x.len(), y.len(), x, y)?;

    // Each row runs from left to right, starting at y = 0.
    let z = [0., 1., 2., 0., 1., 2.];
    let out = grid.contours(&z, &[0.5], Layers::Lines)?;
    println!("Vertical line at x = 0.5  {:?}", out.lines);

    let z = [0., 0., 0., 1., 1., 1.];
    let out = grid.contours(&z, &[0.5], Layers::Lines)?;
    println!("Horizontal line at y = 0.5  {:?}", out.lines);
    Ok(())
}
