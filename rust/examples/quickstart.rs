//! Trace a line and fill a band on one square.
// example:imports
use contour::{Engine, Layers};
// end-example

fn main() -> contour::Result<()> {
    // example:setup
    let mut grid = Engine::grid(2, 2, vec![0., 1.], vec![0., 1.])?;
    let samples = [0., 1., 0., 1.];
    // end-example

    // example:line
    let line = grid.contours(&samples, &[0.5], Layers::Lines)?;
    println!("{:?}", line.lines);
    // end-example
    assert_eq!(line.lines, [[0.5, 1.], [0.5, 0.]]);

    // example:band
    let band = grid.contours(&samples, &[0.25, 0.75], Layers::Fills)?;
    println!("{:?}", band.fills);
    // end-example
    assert_eq!(
        band.fills,
        [[0.25, 1.], [0.25, 0.], [0.75, 0.], [0.75, 1.], [0.25, 1.]]
    );
    Ok(())
}
